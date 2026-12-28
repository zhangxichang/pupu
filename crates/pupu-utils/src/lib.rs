use eyre::{Result, eyre};

pub trait OptionGet<T> {
    fn get(self) -> Result<T>;
}
impl<T> OptionGet<T> for Option<T> {
    fn get(self) -> Result<T> {
        self.ok_or(eyre!("空值"))
    }
}

pub trait MapStringError<T> {
    fn mse(self) -> Result<T, String>;
}
impl<T> MapStringError<T> for Result<T, eyre::Report> {
    fn mse(self) -> Result<T, String> {
        self.map_err(|err| err.to_string())
    }
}
