use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

/// Active text-input mode in the main browser.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum InputMode {
    #[default]
    Normal,
    Search,
    Command,
}

/// Complete separation of UI keybinding contexts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyContext {
    Normal,
    Search,
    Command,
    Blind,
    Help,
    MetadataView,
    MetadataEdit,
    MetadataFieldEdit,
}

/// Top-level library and queue tabs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tab {
    #[default]
    Tracks,
    Artists,
    Albums,
    Queue,
}

/// Logical user actions produced by keybindings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    MoveDown,
    MoveUp,
    Back,
    Open,
    JumpTop,
    JumpBottom,
    SwitchTab(Tab),
    ToggleViewLayout,
    ToggleBlindMode,
    FocusNextPane,
    StartSearch,
    NextMatch,
    PrevMatch,
    AddToQueue,
    RemoveFromQueue,
    TogglePause,
    NextTrack,
    PrevTrack,
    SeekForward,
    SeekBackward,
    VolumeUp,
    VolumeDown,
    ToggleMute,
    StartCommand,
    OpenMetadata,
    EnterEditMode,
    ExitEditMode,
    EditField,
    SaveMetadata,
    CloseMetadata,
    ToggleHelp,
    Escape,
    Quit,
    InputChar(char),
    InputBackspace,
    InputSubmit,
    None,
}

/// Translates raw terminal key events into `Action`s per `KeyContext`.
#[derive(Debug, Default)]
pub struct KeyMapper {
    pending_g: bool,
}

impl KeyMapper {
    pub fn map_key(&mut self, ctx: KeyContext, key: KeyEvent) -> Action {
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
            return Action::Quit;
        }

        match ctx {
            KeyContext::Normal => self.map_normal(key),
            KeyContext::Search | KeyContext::Command | KeyContext::MetadataFieldEdit => {
                self.map_text_input(key)
            }
            KeyContext::Blind => self.map_blind(key),
            KeyContext::Help => self.map_help(key),
            KeyContext::MetadataView => self.map_metadata_view(key),
            KeyContext::MetadataEdit => self.map_metadata_edit(key),
        }
    }

    fn check_gg(&mut self, key: KeyEvent) -> Option<Action> {
        if self.pending_g {
            self.pending_g = false;
            if key.code == KeyCode::Char('g') {
                return Some(Action::JumpTop);
            }
        }
        if key.code == KeyCode::Char('g') {
            self.pending_g = true;
            return Some(Action::None);
        }
        None
    }

    fn map_normal(&mut self, key: KeyEvent) -> Action {
        if let Some(act) = self.check_gg(key) {
            return act;
        }
        match key.code {
            KeyCode::Char('G') => Action::JumpBottom,
            KeyCode::Char('j') | KeyCode::Down => Action::MoveDown,
            KeyCode::Char('k') | KeyCode::Up => Action::MoveUp,
            KeyCode::Char('h') | KeyCode::Left => Action::Back,
            KeyCode::Char('l') | KeyCode::Right | KeyCode::Enter => Action::Open,
            KeyCode::Char('1') => Action::SwitchTab(Tab::Tracks),
            KeyCode::Char('2') => Action::SwitchTab(Tab::Artists),
            KeyCode::Char('3') => Action::SwitchTab(Tab::Albums),
            KeyCode::Char('4') => Action::SwitchTab(Tab::Queue),
            KeyCode::Char('v') => Action::ToggleViewLayout,
            KeyCode::Char('b') => Action::ToggleBlindMode,
            KeyCode::Char('M') => Action::OpenMetadata,
            KeyCode::Char('m') => Action::ToggleMute,
            KeyCode::Tab => Action::FocusNextPane,
            KeyCode::Char('/') => Action::StartSearch,
            KeyCode::Char('n') => Action::NextMatch,
            KeyCode::Char('N') => Action::PrevMatch,
            KeyCode::Char('a') => Action::AddToQueue,
            KeyCode::Char('d') => Action::RemoveFromQueue,
            KeyCode::Char(' ') => Action::TogglePause,
            KeyCode::Char(']') => Action::NextTrack,
            KeyCode::Char('[') => Action::PrevTrack,
            KeyCode::Char('>') => Action::SeekForward,
            KeyCode::Char('<') => Action::SeekBackward,
            KeyCode::Char('+') | KeyCode::Char('=') => Action::VolumeUp,
            KeyCode::Char('-') => Action::VolumeDown,
            KeyCode::Char(':') => Action::StartCommand,
            KeyCode::Char('?') => Action::ToggleHelp,
            KeyCode::Esc => Action::Escape,
            KeyCode::Char('q') => Action::Quit,
            _ => Action::None,
        }
    }

    fn map_blind(&mut self, key: KeyEvent) -> Action {
        self.pending_g = false;
        match key.code {
            KeyCode::Char('b') => Action::ToggleBlindMode,
            KeyCode::Char(' ') => Action::TogglePause,
            KeyCode::Char(']') => Action::NextTrack,
            KeyCode::Char('+') | KeyCode::Char('=') => Action::VolumeUp,
            KeyCode::Char('-') => Action::VolumeDown,
            KeyCode::Char('m') => Action::ToggleMute,
            KeyCode::Char('?') => Action::ToggleHelp,
            KeyCode::Esc => Action::Escape,
            KeyCode::Char('q') => Action::Quit,
            _ => Action::None,
        }
    }

    fn map_help(&mut self, key: KeyEvent) -> Action {
        if let Some(act) = self.check_gg(key) {
            return act;
        }
        match key.code {
            KeyCode::Char('G') => Action::JumpBottom,
            KeyCode::Char('j') | KeyCode::Down => Action::MoveDown,
            KeyCode::Char('k') | KeyCode::Up => Action::MoveUp,
            KeyCode::Char('?') | KeyCode::Esc | KeyCode::Char('q') => Action::ToggleHelp,
            _ => Action::None,
        }
    }

    fn map_metadata_view(&mut self, key: KeyEvent) -> Action {
        if let Some(act) = self.check_gg(key) {
            return act;
        }
        match key.code {
            KeyCode::Char('G') => Action::JumpBottom,
            KeyCode::Char('j') | KeyCode::Down => Action::MoveDown,
            KeyCode::Char('k') | KeyCode::Up => Action::MoveUp,
            KeyCode::Char('e') => Action::EnterEditMode,
            KeyCode::Char(' ') => Action::TogglePause,
            KeyCode::Char(']') => Action::NextTrack,
            KeyCode::Char('[') => Action::PrevTrack,
            KeyCode::Char('>') => Action::SeekForward,
            KeyCode::Char('<') => Action::SeekBackward,
            KeyCode::Char('+') | KeyCode::Char('=') => Action::VolumeUp,
            KeyCode::Char('-') => Action::VolumeDown,
            KeyCode::Char('m') => Action::ToggleMute,
            KeyCode::Char('?') => Action::ToggleHelp,
            KeyCode::Esc | KeyCode::Char('q') | KeyCode::Char('h') | KeyCode::Char('M') => {
                Action::CloseMetadata
            }
            _ => Action::None,
        }
    }

    fn map_metadata_edit(&mut self, key: KeyEvent) -> Action {
        if let Some(act) = self.check_gg(key) {
            return act;
        }
        match key.code {
            KeyCode::Char('G') => Action::JumpBottom,
            KeyCode::Char('j') | KeyCode::Down => Action::MoveDown,
            KeyCode::Char('k') | KeyCode::Up => Action::MoveUp,
            KeyCode::Enter | KeyCode::Char('e') => Action::EditField,
            KeyCode::Char('s') => Action::SaveMetadata,
            KeyCode::Char('?') => Action::ToggleHelp,
            KeyCode::Esc | KeyCode::Char('q') => Action::ExitEditMode,
            _ => Action::None,
        }
    }

    fn map_text_input(&mut self, key: KeyEvent) -> Action {
        self.pending_g = false;
        match key.code {
            KeyCode::Esc => Action::Escape,
            KeyCode::Enter => Action::InputSubmit,
            KeyCode::Backspace => Action::InputBackspace,
            KeyCode::Char(c) => Action::InputChar(c),
            _ => Action::None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    #[test]
    fn maps_gg_and_single_keys() {
        let mut mapper = KeyMapper::default();
        assert_eq!(
            mapper.map_key(KeyContext::Normal, key(KeyCode::Char('g'))),
            Action::None
        );
        assert_eq!(
            mapper.map_key(KeyContext::Normal, key(KeyCode::Char('g'))),
            Action::JumpTop
        );
        assert_eq!(
            mapper.map_key(KeyContext::Normal, key(KeyCode::Char(' '))),
            Action::TogglePause
        );
    }

    #[test]
    fn separates_metadata_view_and_edit_contexts() {
        let mut mapper = KeyMapper::default();
        assert_eq!(
            mapper.map_key(KeyContext::MetadataView, key(KeyCode::Char('s'))),
            Action::None
        );
        assert_eq!(
            mapper.map_key(KeyContext::MetadataView, key(KeyCode::Char('e'))),
            Action::EnterEditMode
        );
        assert_eq!(
            mapper.map_key(KeyContext::MetadataEdit, key(KeyCode::Char('s'))),
            Action::SaveMetadata
        );
    }
}
