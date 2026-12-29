//! Fullscreen §3 between renderers: the zone's answers to the documents that ask for the screen, and what it tells those around them.

use apiclient_messages::visit::Input;
use apiclient_messages::windows::Navigable;

use super::{Root, Solving, WindowId};
use crate::full_screen::{Tell, Tells};

impl Solving {
    /// The document hears that it has the screen, by which its `Did::Fills` is answered, or that it has it no more, or what is in one of its frames.
    pub fn fills(&mut self, tell: Tell) {
        let (page, document) = tell.root;
        let told = match tell.tells {
            Tells::Own(is_on, number) => Input::Fills { is_on, number },
            Tells::Frame(window, is_on) => Input::FrameFills { window, is_on },
        };
        self.tells(page, document, told);
        for (window, number) in tell.frames {
            self.tells(page, document, Input::FrameSettles { window, number });
        }
    }

    /// The document of another renderer that this one is in a frame of, and its number for the window of that.
    pub fn container(&self, (page, document): Root) -> Option<(Root, Navigable)> {
        let own = self.pages.get(&page)?.roots.get(&document)?.window;
        let (page, window) = self.windows.container(page, own)?;
        let around = self.windows.root_around(page, window)?;
        Some(((page, self.root_at(page, around)?), window))
    }

    /// The documents of a tab that are the first of theirs in a renderer, each before those that are in it.
    pub fn documents_of(&self, tab: WindowId) -> Vec<Root> {
        let all = self.windows.roots(tab).into_iter();
        all.filter_map(|(page, window)| Some((page, self.root_at(page, window)?)))
            .collect()
    }

    /// The outermost of the documents that its renderer has around it, by which the others know it.
    pub fn outermost(&self, (page, document): Root) -> Root {
        let own = self.pages.get(&page);
        (page, own.map_or(document, |own| own.outer_of(document)))
    }

    /// Whether the document is there and in the tab that the person has before them, without which it has no layout.
    pub fn is_seen(&self, (page, document): Root) -> bool {
        let page = self.pages.get(&page);
        let own = page.and_then(|page| page.roots.get(&document));
        own.is_some_and(|own| !own.sizes.is_hidden)
    }

    /// How large the window of a document is, in pixels of the screen.
    pub fn size_of(&self, (page, document): Root) -> [u32; 2] {
        let page = self.pages.get(&page);
        let own = page.and_then(|page| page.roots.get(&document));
        own.map_or([0; 2], |own| [own.sizes.page.width, own.sizes.page.height])
    }
}
