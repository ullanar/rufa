use std::path::Path;

use crate::catalog::Catalog;
use crate::{Bundle, Names, Sde};

#[derive(Debug)]
pub enum LoadError {
    Io(std::io::Error),
    Sde(crate::Error),
}

impl std::fmt::Display for LoadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LoadError::Io(e) => write!(f, "{e}"),
            LoadError::Sde(e) => write!(f, "{e}"),
        }
    }
}

pub struct Game {
    pub sde: Sde,
    pub names: Option<Names>,
    pub catalog: Catalog,
}

impl Game {
    pub fn load(dir: &Path) -> Result<&'static Game, LoadError> {
        let Bundle { sde, names } = Bundle::open(dir)?;
        let catalog = Catalog::build(&sde.root());
        Ok(Box::leak(Box::new(Game {
            sde,
            names,
            catalog,
        })))
    }

    pub fn info(&'static self) -> &'static Sde {
        &self.sde
    }

    pub fn build_number(&self) -> i32 {
        self.sde.build_number()
    }

    pub fn type_name(&self, type_id: i32) -> &str {
        self.sde.get_type(type_id).map(|t| t.name()).unwrap_or("")
    }
}
