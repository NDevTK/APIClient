//! Fullscreen §3 between renderers: the zone's answers to the documents that ask for the screen, and what it tells those around them.

use apiclient_messages::visit::Input;

use super::{Root, Solving, WindowId};

impl Solving {
    /// The answer to `Did::Fills`, or that the screen is taken from the document.
    pub fn fills(&mut self, (page, document): Root, is_on: bool) {
        self.tells(page, document, Input::Fills { is_on });
    }

    /// The containers of the document hear that it has the screen, the innermost first. That it has it no more is for the innermost alone, whose
    /// document may have the screen for itself.
    pub fn frames_fill(&mut self, (page, document): Root, is_on: bool) {
        let roots = self.pages.get(&page).map(|page| &page.roots);
        let own = roots.and_then(|roots| roots.get(&document));
        let mut at = own.map(|own| (page, own.window));
        while let Some((page, window)) =
            at.and_then(|(page, own)| self.windows.container(page, own))
        {
            self.has(page, Input::FrameFills { window, is_on });
            let around = self.windows.root_around(page, window);
            at = around.filter(|_| is_on).map(|around| (page, around));
        }
    }

    /// No document of the tab has the screen any more. They hear of that, but for this one.
    pub fn leave_screen(&mut self, tab: WindowId, but: Option<Root>) {
        for (page, window) in self.windows.roots(tab) {
            let document = self.root_at(page, window);
            let document = document.filter(|of| but != Some((page, *of)));
            if let Some(document) = document {
                self.fills((page, document), false);
            }
        }
    }

    /// How large the window of a document is, in pixels of the screen.
    pub fn size_of(&self, (page, document): Root) -> [u32; 2] {
        let page = self.pages.get(&page);
        let own = page.and_then(|page| page.roots.get(&document));
        own.map_or([0; 2], |own| [own.sizes.page.width, own.sizes.page.height])
    }
}
