use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

/// Active input mode in the terminal UI.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum InputMode {
    #[default]
    Normal,
    Search,
    Command,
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
    StartCommand,
    ToggleHelp,
    Escape,
    Quit,
    InputChar(char),
    InputBackspace,
    InputSubmit,
    None,
}

/// Translates raw terminal key events into `Action`s.
#[derive(Debug, Default)]
pub struct KeyMapper {
    pending_g: bool,
}

impl KeyMapper {
    pub fn map_key(&mut self, mode: InputMode, key: KeyEvent) -> Action {
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
            return Action::Quit;
        }

        match mode {
            InputMode::Normal => self.map_normal(key),
            InputMode::Search | InputMode::Command => self.map_text_input(key),
        }
    }

    fn map_normal(&mut self, key: KeyEvent) -> Action {
        if self.pending_g {
            self.pending_g = false;
            if key.code == KeyCode::Char('g') {
                return Action::JumpTop;
            }
        }

        match key.code {
            KeyCode::Char('g') => {
                self.pending_g = true;
                Action::None
            }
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
        assert_eq!(mapper.map_key(InputMode::Normal, key(KeyCode::Char('g'))), Action::None);
        assert_eq!(
            mapper.map_key(InputMode::Normal, key(KeyCode::Char('g'))),
            Action::JumpTop
        );
        assert_eq!(
            mapper.map_key(InputMode::Normal, key(KeyCode::Char(' '))),
            Action::TogglePause
        );
    }
}
