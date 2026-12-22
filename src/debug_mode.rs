//! Native Rubber Duck Debugging Mode state machine (zero Win32 dependencies).
//!
//! Guides the developer through 5 short, predefined questions in Brazilian
//! Portuguese without recording answers, accessing code, or persisting sessions.

pub const TOTAL_QUESTIONS: usize = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DebugStep {
    Inactive,
    Intro,
    Question(usize), // 0..TOTAL_QUESTIONS
    Conclusion,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DebugExpression {
    None,
    Curious,
    Attentive,
    Confused,
    Satisfied,
}

const INTRO_NORMAL: &str = "Tá bom, me explica esse problema.";
const INTRO_TRASH: &str = "Beleza, despeja essa bomba aí.";

const QUESTIONS_NORMAL: [&str; TOTAL_QUESTIONS] = [
    "O que você esperava que acontecesse?",
    "E o que aconteceu de verdade?",
    "Você consegue reproduzir o problema?",
    "Qual foi a última coisa que você mudou antes disso começar?",
    "Você já conseguiu descobrir onde o problema começa?",
];

const QUESTIONS_TRASH: [&str; TOTAL_QUESTIONS] = [
    "Tá, mas o que você achou que essa porcaria ia fazer?",
    "E o que essa desgraça fez de verdade?",
    "Você consegue reproduzir essa obra de arte?",
    "Qual foi a última genialidade que você mexeu antes de quebrar?",
    "Você pelo menos já achou onde começa esse incêndio?",
];

const INTRO_SWEAR: &str = "Beleza, despeja essa merda aí.";

const QUESTIONS_SWEAR: [&str; TOTAL_QUESTIONS] = [
    "Que porra você achou que isso ia fazer?",
    "E que merda isso fez de verdade?",
    "Consegue reproduzir essa bosta?",
    "Que cagada você mexeu antes de quebrar?",
    "Já achou onde começa essa porra?",
];

const CONCLUSION_SWEAR: &str = "Viu, caralho? Até um pato resolveu.";

const CONCLUSION_NORMAL: &str = "Viu? Você só precisava conversar com um pato.";
const CONCLUSION_TRASH: &str = "Viu? Até um pato resolveu sua terapia.";

#[derive(Debug, Clone)]
pub struct DebugSession {
    /// Palavrões no Modo Trash.
    pub swearing: bool,
    step: DebugStep,
    just_went_back: bool,
}

impl Default for DebugSession {
    fn default() -> Self {
        Self {
            swearing: false,
            step: DebugStep::Inactive,
            just_went_back: false,
        }
    }
}

impl DebugSession {
    #[cfg(test)]
    pub fn step(&self) -> DebugStep {
        self.step
    }

    pub fn is_active(&self) -> bool {
        self.step != DebugStep::Inactive
    }

    /// Start a new debugging session from the introduction.
    pub fn start(&mut self) {
        self.step = DebugStep::Intro;
        self.just_went_back = false;
    }

    /// Advance forward one step. Finishing the conclusion ends the session cleanly.
    pub fn next(&mut self) {
        self.just_went_back = false;
        self.step = match self.step {
            DebugStep::Inactive => DebugStep::Inactive,
            DebugStep::Intro => DebugStep::Question(0),
            DebugStep::Question(i) if i + 1 < TOTAL_QUESTIONS => DebugStep::Question(i + 1),
            DebugStep::Question(_) => DebugStep::Conclusion,
            DebugStep::Conclusion => DebugStep::Inactive,
        };
    }

    /// Go back one step when possible.
    pub fn back(&mut self) -> bool {
        let prev = match self.step {
            DebugStep::Inactive | DebugStep::Intro => return false,
            DebugStep::Question(0) => DebugStep::Intro,
            DebugStep::Question(i) => DebugStep::Question(i - 1),
            DebugStep::Conclusion => DebugStep::Question(TOTAL_QUESTIONS - 1),
        };
        self.step = prev;
        self.just_went_back = true;
        true
    }

    /// Cancel the session immediately from any step.
    pub fn cancel(&mut self) {
        self.step = DebugStep::Inactive;
        self.just_went_back = false;
    }

    pub fn can_go_back(&self) -> bool {
        matches!(self.step, DebugStep::Question(_) | DebugStep::Conclusion)
    }

    /// Progress badge text (e.g. `"2/5"`) during the 5 questions.
    pub fn progress_label(&self) -> Option<&'static str> {
        match self.step {
            DebugStep::Question(0) => Some("1/5"),
            DebugStep::Question(1) => Some("2/5"),
            DebugStep::Question(2) => Some("3/5"),
            DebugStep::Question(3) => Some("4/5"),
            DebugStep::Question(4) => Some("5/5"),
            _ => None,
        }
    }

    /// Primary button label matching the current step.
    pub fn next_button_label(&self) -> &'static str {
        match self.step {
            DebugStep::Intro => "Começar →",
            DebugStep::Question(i) if i + 1 < TOTAL_QUESTIONS => "Próxima →",
            DebugStep::Question(_) => "Concluir →",
            DebugStep::Conclusion => "Fechar",
            DebugStep::Inactive => "",
        }
    }

    /// Prompt text for the active step in Brazilian Portuguese.
    pub fn text(&self, trash_mode: bool) -> Option<&'static str> {
        match self.step {
            DebugStep::Inactive => None,
            DebugStep::Intro => Some(if trash_mode && self.swearing {
                INTRO_SWEAR
            } else if trash_mode {
                INTRO_TRASH
            } else {
                INTRO_NORMAL
            }),
            DebugStep::Question(i) => {
                let pool = if trash_mode && self.swearing {
                    &QUESTIONS_SWEAR
                } else if trash_mode {
                    &QUESTIONS_TRASH
                } else {
                    &QUESTIONS_NORMAL
                };
                pool.get(i).copied()
            }
            DebugStep::Conclusion => Some(if trash_mode && self.swearing {
                CONCLUSION_SWEAR
            } else if trash_mode {
                CONCLUSION_TRASH
            } else {
                CONCLUSION_NORMAL
            }),
        }
    }

    /// Combined accessible string exposed to UI Automation / screen readers.
    pub fn accessible_text(&self, trash_mode: bool) -> Option<String> {
        let body = self.text(trash_mode)?;
        if let Some(p) = self.progress_label() {
            Some(format!("{p}: {body}"))
        } else {
            Some(body.to_string())
        }
    }

    /// Expression hint for the duck character during the session.
    pub fn expression_hint(&self) -> DebugExpression {
        if self.just_went_back {
            return DebugExpression::Confused;
        }
        match self.step {
            DebugStep::Inactive => DebugExpression::None,
            DebugStep::Intro => DebugExpression::Curious,
            DebugStep::Question(_) => DebugExpression::Attentive,
            DebugStep::Conclusion => DebugExpression::Satisfied,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn walks_full_normal_mode_flow_and_ends_cleanly() {
        let mut s = DebugSession::default();
        assert!(!s.is_active());
        assert_eq!(s.text(false), None);

        s.start();
        assert_eq!(s.step(), DebugStep::Intro);
        assert_eq!(s.text(false), Some(INTRO_NORMAL));
        assert_eq!(s.progress_label(), None);
        assert!(!s.can_go_back());
        assert_eq!(s.expression_hint(), DebugExpression::Curious);

        for idx in 0..TOTAL_QUESTIONS {
            s.next();
            assert_eq!(s.step(), DebugStep::Question(idx));
            assert_eq!(s.text(false), Some(QUESTIONS_NORMAL[idx]));
            assert_eq!(
                s.progress_label(),
                Some(["1/5", "2/5", "3/5", "4/5", "5/5"][idx])
            );
            assert!(s.can_go_back());
            assert_eq!(s.expression_hint(), DebugExpression::Attentive);
        }

        s.next();
        assert_eq!(s.step(), DebugStep::Conclusion);
        assert_eq!(s.text(false), Some(CONCLUSION_NORMAL));
        assert_eq!(s.expression_hint(), DebugExpression::Satisfied);

        s.next();
        assert!(!s.is_active());
        assert_eq!(s.text(false), None);
    }

    #[test]
    fn back_navigation_sets_confused_expression() {
        let mut s = DebugSession::default();
        s.start();
        assert!(!s.back(), "cannot go back from Intro");
        s.next(); // Q1
        s.next(); // Q2
        assert!(s.back());
        assert_eq!(s.step(), DebugStep::Question(0));
        assert_eq!(s.expression_hint(), DebugExpression::Confused);
        s.next(); // Q2 again clears confused state
        assert_eq!(s.expression_hint(), DebugExpression::Attentive);
    }

    #[test]
    fn cancel_works_from_every_step() {
        let mut s = DebugSession::default();
        let steps = [
            DebugStep::Intro,
            DebugStep::Question(0),
            DebugStep::Question(1),
            DebugStep::Question(2),
            DebugStep::Question(3),
            DebugStep::Question(4),
            DebugStep::Conclusion,
        ];
        for target in steps {
            s.step = target;
            s.just_went_back = true;
            s.cancel();
            assert!(!s.is_active());
            assert_eq!(s.expression_hint(), DebugExpression::None);
        }
    }

    #[test]
    fn trash_mode_switches_wording_live_without_losing_step() {
        let mut s = DebugSession::default();
        s.start();
        s.next();
        assert_eq!(s.text(false), Some(QUESTIONS_NORMAL[0]));
        assert_eq!(s.text(true), Some(QUESTIONS_TRASH[0]));
        assert_eq!(s.progress_label(), Some("1/5"));
        assert_eq!(
            s.accessible_text(false).as_deref(),
            Some("1/5: O que você esperava que acontecesse?")
        );
    }
}
