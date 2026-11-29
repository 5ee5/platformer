/// One physics tick's worth of player input.
///
/// This is plain data (no macroquad calls) so tests can script input sequences.
#[derive(Clone, Copy, Debug, Default)]
pub struct Input {
    pub left: bool,
    pub right: bool,
    /// Jump button is currently down.
    pub jump_held: bool,
    /// Jump button went down since the previous physics tick.
    pub jump_pressed: bool,
}

impl Input {
    /// -1.0 for left, 1.0 for right, 0.0 for neither or both.
    pub fn move_dir(&self) -> f32 {
        match (self.left, self.right) {
            (true, false) => -1.0,
            (false, true) => 1.0,
            _ => 0.0,
        }
    }
}
