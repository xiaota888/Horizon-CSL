// SPDX-License-Identifier: GPL-3.0-only
#[derive(Debug)]
pub enum Error {
    Invalid(String),
    Image(image::ImageError),
}
impl From<image::ImageError> for Error {
    fn from(e: image::ImageError) -> Self {
        Self::Image(e)
    }
}
pub type Result<T> = std::result::Result<T, Error>;
