use serde::Serialize;

#[derive(Serialize, Default, Debug)]
pub struct Out {
    pub text: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub alt: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub tooltip: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub class: String,
}

impl Out {
    pub fn new(text: impl Into<String>) -> Self {
        Out {
            text: text.into(),
            ..Default::default()
        }
    }
    pub fn class(mut self, c: impl Into<String>) -> Self {
        self.class = c.into();
        self
    }
    pub fn tooltip(mut self, t: impl Into<String>) -> Self {
        self.tooltip = t.into();
        self
    }
    pub fn emit(result: anyhow::Result<Option<Self>>) {
        if let Ok(Some(out)) = result {
            if let Ok(s) = serde_json::to_string(&out) {
                println!("{s}");
            }
        }
    }
}
