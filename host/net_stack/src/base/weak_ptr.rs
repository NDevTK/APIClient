//! base::WeakPtr and base::WeakPtrFactory (base/memory/weak_ptr.h at 159.0.8154.112) over Rc. A target lives in an
//! Rc its owner holds, and its factory hands out WeakPtrs that stop resolving once the factory invalidates them or
//! is dropped, where Chrome's destructor runs. A std Weak alone would go on resolving while a caller's temporary
//! Rc keeps the target allocated after its owner let it go, which Chrome's WeakPtr never does.
//!
//! Not ported: InvalidateWeakPtrsAndDoom, sequence binding, and the const conversions; this crate's targets are
//! single-threaded by construction (Rc).

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

/// The validity flag a factory shares with the WeakPtrs it handed out since its last invalidation.
type Flag = Rc<Cell<bool>>;

/// base::WeakPtr: null, or a target and the flag that says whether it may still be reached.
pub struct WeakPtr<T: ?Sized> {
    target: Option<(Weak<T>, Flag)>,
}

impl<T: ?Sized> WeakPtr<T> {
    /// A null WeakPtr.
    pub fn null() -> Self {
        Self { target: None }
    }

    /// get: the target, unless this is null or was invalidated.
    pub fn get(&self) -> Option<Rc<T>> {
        let (target, flag) = self.target.as_ref()?;
        if !flag.get() {
            return None;
        }
        Some(
            target
                .upgrade()
                .expect("a valid WeakPtr's target is held by its owner"),
        )
    }

    /// WasInvalidated: not null, and invalidated.
    pub fn was_invalidated(&self) -> bool {
        self.target.as_ref().is_some_and(|(_, flag)| !flag.get())
    }

    /// MaybeValid: not invalidated, as far as this sequence knows.
    pub fn maybe_valid(&self) -> bool {
        self.target.as_ref().is_some_and(|(_, flag)| flag.get())
    }

    /// The conversion to a WeakPtr<U> that C++ makes wherever a T* converts to a U*: `upcast` is that conversion
    /// of the target, an unsizing coercion such as `|target| target` returning a Weak<dyn Trait>. The result shares
    /// this one's validity.
    pub fn upcast<U: ?Sized>(self, upcast: impl FnOnce(Weak<T>) -> Weak<U>) -> WeakPtr<U> {
        WeakPtr {
            target: self.target.map(|(target, flag)| (upcast(target), flag)),
        }
    }

    /// operator==: both null, or both handed out for one target.
    pub fn ptr_eq(&self, other: &Self) -> bool {
        match (&self.target, &other.target) {
            (None, None) => true,
            (Some((a, _)), Some((b, _))) => Weak::ptr_eq(a, b),
            _ => false,
        }
    }
}

impl<T: ?Sized> Clone for WeakPtr<T> {
    fn clone(&self) -> Self {
        Self {
            target: self.target.clone(),
        }
    }
}

impl<T: ?Sized> Default for WeakPtr<T> {
    fn default() -> Self {
        Self::null()
    }
}

/// base::WeakPtrFactory, made with its target's Weak (Rc::new_cyclic gives one to a target that holds its own
/// factory). Dropping it invalidates its WeakPtrs.
pub struct WeakPtrFactory<T: ?Sized> {
    target: Weak<T>,
    flag: RefCell<Flag>,
}

impl<T: ?Sized> WeakPtrFactory<T> {
    pub fn new(target: Weak<T>) -> Self {
        Self {
            target,
            flag: RefCell::new(Rc::new(Cell::new(true))),
        }
    }

    pub fn get_weak_ptr(&self) -> WeakPtr<T> {
        WeakPtr {
            target: Some((self.target.clone(), self.flag.borrow().clone())),
        }
    }

    /// InvalidateWeakPtrs: every WeakPtr handed out so far stops resolving; later ones resolve.
    pub fn invalidate_weak_ptrs(&self) {
        self.flag.borrow().set(false);
        self.flag.replace(Rc::new(Cell::new(true)));
    }

    /// HasWeakPtrs: a WeakPtr handed out since the last invalidation still exists.
    pub fn has_weak_ptrs(&self) -> bool {
        Rc::strong_count(&self.flag.borrow()) > 1
    }
}

impl<T: ?Sized> Drop for WeakPtrFactory<T> {
    fn drop(&mut self) {
        self.flag.borrow().set(false);
    }
}

#[cfg(test)]
mod tests {
    //! base/memory/weak_ptr_unittest.cc's single-sequence cases. A test's `data` is an Rc beside its factory, and
    //! leaving a scope is dropping the factory. UpCast converts to a trait object, Rust's base class. Not ported:
    //! ConversionOffsetsPointer and the Const cases (C++ pointer conversions), BooleanTesting and
    //! ComparisonToNull (C++ operators), InvalidateWeakPtrsAndDoom, and the cases about threads and sequences.

    use super::*;

    fn data() -> Rc<i32> {
        Rc::new(0)
    }

    fn same(ptr: &WeakPtr<i32>, data: &Rc<i32>) -> bool {
        ptr.get().is_some_and(|p| Rc::ptr_eq(&p, data))
    }

    #[test]
    fn basic() {
        let data = data();
        let factory = WeakPtrFactory::new(Rc::downgrade(&data));
        let ptr = factory.get_weak_ptr();
        assert!(same(&ptr, &data));
    }

    #[test]
    fn comparison() {
        let data = data();
        let factory = WeakPtrFactory::new(Rc::downgrade(&data));
        let ptr = factory.get_weak_ptr();
        let ptr2 = ptr.clone();
        assert!(ptr.ptr_eq(&ptr2));
    }

    #[test]
    fn move_() {
        let data = data();
        let factory = WeakPtrFactory::new(Rc::downgrade(&data));
        let ptr = factory.get_weak_ptr();
        let mut ptr2 = factory.get_weak_ptr();
        let ptr3 = std::mem::take(&mut ptr2);
        assert!(!ptr.ptr_eq(&ptr2));
        assert!(ptr.ptr_eq(&ptr3));
    }

    #[test]
    fn out_of_scope() {
        let mut ptr = WeakPtr::null();
        assert!(ptr.get().is_none());
        let data = data();
        {
            let factory = WeakPtrFactory::new(Rc::downgrade(&data));
            ptr = factory.get_weak_ptr();
        }
        assert!(ptr.get().is_none());
    }

    #[test]
    fn multiple() {
        let data = data();
        let (a, b);
        {
            let factory = WeakPtrFactory::new(Rc::downgrade(&data));
            a = factory.get_weak_ptr();
            b = factory.get_weak_ptr();
            assert!(same(&a, &data));
            assert!(same(&b, &data));
        }
        assert!(a.get().is_none());
        assert!(b.get().is_none());
    }

    #[test]
    fn multiple_staged() {
        let data = data();
        let a;
        {
            let factory = WeakPtrFactory::new(Rc::downgrade(&data));
            a = factory.get_weak_ptr();
            {
                let _b = factory.get_weak_ptr();
            }
            assert!(a.get().is_some());
        }
        assert!(a.get().is_none());
    }

    trait Base {}
    impl Base for i32 {}

    #[test]
    fn up_cast() {
        let data = data();
        let factory = WeakPtrFactory::new(Rc::downgrade(&data));
        let ptr: WeakPtr<dyn Base> = factory
            .get_weak_ptr()
            .upcast(|target| -> Weak<dyn Base> { target });
        let base: Rc<dyn Base> = data.clone();
        assert!(Rc::ptr_eq(&ptr.get().expect("the target"), &base));
    }

    #[test]
    fn construct_from_nullptr() {
        let ptr: WeakPtr<i32> = WeakPtr::null();
        assert!(ptr.get().is_none());
    }

    #[test]
    fn invalidate_weak_ptrs() {
        let data = data();
        let factory = WeakPtrFactory::new(Rc::downgrade(&data));
        let ptr = factory.get_weak_ptr();
        assert!(same(&ptr, &data));
        assert!(factory.has_weak_ptrs());
        factory.invalidate_weak_ptrs();
        assert!(ptr.get().is_none());
        assert!(!factory.has_weak_ptrs());

        // The factory makes new weak pointers after an invalidation, valid until the next.
        let ptr2 = factory.get_weak_ptr();
        assert!(same(&ptr2, &data));
        assert!(factory.has_weak_ptrs());
        factory.invalidate_weak_ptrs();
        assert!(ptr2.get().is_none());
        assert!(!factory.has_weak_ptrs());
    }

    #[test]
    fn was_invalidated_by_factory_destruction() {
        let mut ptr = WeakPtr::null();
        assert!(!ptr.was_invalidated());
        let data = data();
        {
            let factory = WeakPtrFactory::new(Rc::downgrade(&data));
            ptr = factory.get_weak_ptr();
            assert!(!ptr.was_invalidated());
        }
        assert!(ptr.was_invalidated());
        ptr = WeakPtr::null();
        assert!(!ptr.was_invalidated());
    }

    #[test]
    fn was_invalidated_by_invalidate_weak_ptrs() {
        let data = data();
        let factory = WeakPtrFactory::new(Rc::downgrade(&data));
        let mut ptr = factory.get_weak_ptr();
        assert!(!ptr.was_invalidated());
        factory.invalidate_weak_ptrs();
        assert!(ptr.was_invalidated());
        ptr = WeakPtr::null();
        assert!(!ptr.was_invalidated());
    }

    #[test]
    fn was_invalidated_whilst_null() {
        let data = data();
        let factory = WeakPtrFactory::new(Rc::downgrade(&data));
        let mut ptr = factory.get_weak_ptr();
        assert!(!ptr.was_invalidated());
        ptr = WeakPtr::null();
        assert!(!ptr.was_invalidated());
        factory.invalidate_weak_ptrs();
        assert!(!ptr.was_invalidated());
    }

    #[test]
    fn maybe_valid_on_same_sequence() {
        let data = data();
        let factory = WeakPtrFactory::new(Rc::downgrade(&data));
        let ptr = factory.get_weak_ptr();
        assert!(ptr.maybe_valid());
        factory.invalidate_weak_ptrs();
        assert!(!ptr.maybe_valid());
    }

    #[test]
    fn has_weak_ptrs() {
        let data = data();
        let factory = WeakPtrFactory::new(Rc::downgrade(&data));
        {
            let _ptr = factory.get_weak_ptr();
            assert!(factory.has_weak_ptrs());
        }
        assert!(!factory.has_weak_ptrs());
    }

    /// The case this type exists for: a caller's temporary Rc does not keep an invalidated WeakPtr resolving.
    #[test]
    fn invalidated_while_a_strong_reference_remains() {
        let data = data();
        let factory = WeakPtrFactory::new(Rc::downgrade(&data));
        let ptr = factory.get_weak_ptr();
        let caller_holds = ptr.get().expect("valid before invalidation");
        factory.invalidate_weak_ptrs();
        assert!(ptr.get().is_none());
        assert_eq!(*caller_holds, 0);
    }
}
