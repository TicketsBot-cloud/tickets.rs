use serde::Serialize;

#[derive(Serialize, Debug)]
#[serde(untagged)]
pub enum Response {
    Success { success: bool, count: usize },
    // No `count` field, so a client that ignores the status code cannot read a 0 from it
    Error { success: bool, error: String },
}

impl Response {
    pub fn success(count: usize) -> Response {
        Response::Success {
            success: true,
            count,
        }
    }

    pub fn error(error: impl Into<String>) -> Response {
        Response::Error {
            success: false,
            error: error.into(),
        }
    }
}
