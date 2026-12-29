include!("zz_shared.inc");
#[global_allocator]
static MEMORY: renderer_solver::Counting = renderer_solver::Counting;
#[test]
fn pages() {
    run("pages")
}
