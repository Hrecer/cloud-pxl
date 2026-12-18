/// Tool indices. Brush and eraser each keep their own brush-radius slot;
/// other tools do not use a radius.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Tool {
    #[default]
    Brush,
    Eraser,
    Fill,
    Picker,
    Select,
    Wand,
    Lasso,
}

impl Tool {
    pub fn name(self) -> &'static str {
        match self {
            Tool::Brush => "brush",
            Tool::Eraser => "eraser",
            Tool::Fill => "fill",
            Tool::Picker => "picker",
            Tool::Select => "select",
            Tool::Wand => "wand",
            Tool::Lasso => "lasso",
        }
    }
}
