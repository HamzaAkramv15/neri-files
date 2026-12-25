// Всё, по чему можно щёлкнуть в окне файлов.

use crate::fm::Mode;
use crate::fsx::Sort;
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    Block,
    Back,
    Fwd,
    Up,
    PathBar,
    Crumb(PathBuf),
    PathField,
    /// место боковой панели (номер в Fm::side)
    Place(usize),
    /// заголовок раздела боковой панели: places | devices | network — свернуть
    Section(&'static str),
    /// пустое место боковой панели (колесо, ПКМ)
    Side,
    Dev(usize),
    Eject(usize),
    /// «подключиться к серверу…» в разделе «сеть»
    Connect,
    /// поле окна подключения: 0 адрес, 1 логин, 2 пароль
    DlgFocus(u8),
    BatchCase,
    StorageGo(usize),
    BatchNum,
    Item(usize, usize),
    Bg(usize),
    Bar(usize),
    ColSort(Sort),
    Tab(usize),
    TabClose(usize),
    TabNew,
    ModeBtn(Mode),
    SplitBtn,
    InfoBtn,
    MenuBtn,
    SearchBtn,
    FilterField,
    FilterClear,
    /// the state screens: read the folder again / go to the home folder
    Retry,
    GoHome,
    MItem(usize),
    MSub(usize),
    MenuBg,
    Dlg(&'static str),
    DlgField,
    DlgApp(usize),
    DlgBit(u32),
    SBool(&'static str),
    SCycle(&'static str),
    SZoom,
    PickOk,
    PickCancel,
    PickName,
    PickFilter,
    JobCancel(u32),
    JobPause(u32),
    Toast,
    Drag,
    Dim,
}

impl neri_px::ui::Action for Act {
    fn block() -> Self {
        Act::Block
    }
}

pub type Ui<'a, 'b> = neri_px::ui::Ui<'a, 'b, Act>;
