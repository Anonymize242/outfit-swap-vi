//! The list of outfits beside the open wheel. The movie (`list.gfx`) is the wardrobe screen of
//! VIper's appearance menu, unchanged. It is loaded once and then only hidden: unloading it can
//! hang the game.

use alloc::string::String;

use viper::{Error, Game, Movie, MovieArg};

static MOVIE: &[u8] = include_bytes!("list.gfx");
/// Rows on screen at once.
pub const ROWS: usize = 9;

#[derive(Clone, PartialEq)]
pub struct View {
    pub counter: String,
    /// `label \t detail \t 1 if worn`, a line each.
    pub rows: String,
    pub highlighted: usize,
    pub hint: &'static str,
}

#[derive(Default)]
pub struct List {
    movie: Option<Movie>,
    failed: bool,
    shown: Option<View>,
}

impl List {
    /// Whether the list can't be shown in this game.
    pub fn failed(&self) -> bool {
        self.failed
    }

    /// Shows this. The movie needs a moment the first time: call it again until then.
    pub fn show(&mut self, g: &Game<'_>, view: View) {
        if self.failed || self.shown.as_ref() == Some(&view) {
            return;
        }
        if let Err(e) = self.draw(g, &view) {
            if !matches!(e, Error::NotReady) {
                viper::log!("the outfit list can't be shown: {e}");
                self.failed = true;
            }
            return;
        }
        if self.shown.replace(view).is_none() {
            viper::log!("outfit list shown");
        }
    }

    fn draw(&mut self, g: &Game<'_>, v: &View) -> viper::Result<()> {
        if self.movie.is_none() {
            self.movie = Some(g.load_movie(MOVIE)?);
        }
        let Some(m) = self.movie.as_mut().filter(|m| m.ready(g)) else { return Err(Error::NotReady) };
        // SAFETY: only called from timers, which run on the home thread in the hook.
        let (w, _) = unsafe { viper_rt::ui::ui_size() }.unwrap_or((1920.0, 1080.0));
        let text = MovieArg::Str;
        let args = [
            MovieArg::Num(f64::from(w) / 1920.0),
            // No title: the game's own bars are there.
            text(""),
            text("OUTFITS"),
            text(""),
            text(&v.counter),
            text(&v.rows),
            MovieArg::Int(v.highlighted as i32),
            text(""),
            text(v.hint),
            text(""),
        ];
        m.call(g, "root.wr_set", &args)?;
        m.show(g)
    }

    pub fn hide(&mut self, g: &Game<'_>) {
        if self.shown.take().is_none() {
            return;
        }
        if let Some(m) = self.movie.as_mut() {
            let _ = m.call(g, "root.wr_hide", &[]);
            m.hide(g);
        }
    }
}
