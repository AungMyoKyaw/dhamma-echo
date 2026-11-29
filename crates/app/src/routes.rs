#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LibraryTab {
    #[default]
    Favorites,
    History,
    Downloads,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Route {
    #[default]
    Home,
    Explore,
    Teachers,
    TeacherDetail(i64),
    Collections,
    CollectionDetail(i64),
    Library(LibraryTab),
    Settings,
}

impl Route {
    pub fn nav_section(self) -> Self {
        match self {
            Self::TeacherDetail(_) => Self::Teachers,
            Self::CollectionDetail(_) => Self::Collections,
            Self::Library(_) => Self::Library(LibraryTab::Favorites),
            other => other,
        }
    }
}
