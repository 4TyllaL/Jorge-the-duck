//! Native Rubber Duck Debugging Mode state machine (zero Win32 dependencies).
//!
//! Guides the developer through 5 short, predefined questions in Brazilian
//! Portuguese. Optional notes live only in memory: they are never written to
//! disk and are dropped when the session ends.

pub const TOTAL_QUESTIONS: usize = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DebugStep {
    Inactive,
    Intro,
    Question(usize), // 0..TOTAL_QUESTIONS
    Conclusion,
}

/// O que está em conversa: cada roteiro tem as suas perguntas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Script {
    #[default]
    Bug,
    Review,
    Decision,
}

impl Script {
    pub const ALL: [Script; 3] = [Script::Bug, Script::Review, Script::Decision];

    /// Nome curto, para caber no botão do balão.
    pub fn label(self) -> &'static str {
        match self {
            Script::Bug => "Bug",
            Script::Review => "Revisão",
            Script::Decision => "Decisão",
        }
    }

    /// Nome por extenso, para o menu e o leitor de tela.
    pub fn name(self) -> &'static str {
        match self {
            Script::Bug => "Bug",
            Script::Review => "Revisão de código",
            Script::Decision => "Decisão técnica",
        }
    }

    /// Etiqueta do balão fora das perguntas.
    pub fn badge(self) -> &'static str {
        match self {
            Script::Bug => "DEBUG",
            Script::Review => "REVISÃO",
            Script::Decision => "DECISÃO",
        }
    }

    fn heading(self) -> &'static str {
        match self {
            Script::Bug => "## Debug com o Jorge",
            Script::Review => "## Revisão de código com o Jorge",
            Script::Decision => "## Decisão técnica com o Jorge",
        }
    }

    /// Introdução e perguntas no tom escolhido.
    fn lines(self, tone: Tone) -> (&'static str, &'static [&'static str; TOTAL_QUESTIONS]) {
        match (self, tone) {
            (Script::Bug, Tone::Normal) => (INTRO_NORMAL, &QUESTIONS_NORMAL),
            (Script::Bug, Tone::Trash) => (INTRO_TRASH, &QUESTIONS_TRASH),
            (Script::Bug, Tone::Swear) => (INTRO_SWEAR, &QUESTIONS_SWEAR),
            (Script::Review, Tone::Normal) => (
                "Me mostra essa mudança antes de mandar.",
                &[
                    "O que essa mudança faz, em uma frase?",
                    "Qual parte você teria mais dificuldade de explicar?",
                    "Quais casos de erro você testou?",
                    "O que dá para tirar sem perder nada?",
                    "Quem ler isso daqui a seis meses vai entender?",
                ],
            ),
            (Script::Review, Tone::Trash) => (
                "Deixa eu ver a arte antes de virar PR.",
                &[
                    "Resume essa obra em uma frase. Se conseguir.",
                    "Qual parte você torce pra ninguém perguntar?",
                    "Testou os erros ou só o caminho feliz, campeão?",
                    "Quanto disso aí é enfeite?",
                    "Daqui a seis meses, alguém entende essa bagunça?",
                ],
            ),
            (Script::Review, Tone::Swear) => (
                "Mostra essa merda antes de virar PR.",
                &[
                    "Que porra essa mudança faz, em uma frase?",
                    "Qual parte tá uma merda e você sabe?",
                    "Testou os erros ou testou porra nenhuma?",
                    "O que dá pra arrancar dessa bosta?",
                    "Daqui a seis meses, quem entende essa merda?",
                ],
            ),
            (Script::Decision, Tone::Normal) => (
                "Vamos decidir isso juntos.",
                &[
                    "Que problema você precisa resolver?",
                    "Quais são as opções, incluindo não fazer nada?",
                    "O que você perde com cada uma?",
                    "Se der errado, é fácil voltar atrás?",
                    "Qual você escolhe, e por quê?",
                ],
            ),
            (Script::Decision, Tone::Trash) => (
                "Não consegue decidir sozinho? Senta aí.",
                &[
                    "Qual é o problema de verdade, sem enrolar?",
                    "Quais opções? 'Reescrever em Rust' não vale.",
                    "E qual é a pegadinha de cada uma?",
                    "Se der ruim, dá pra voltar ou já era?",
                    "Chega de reunião. Qual vai ser, e por quê?",
                ],
            ),
            (Script::Decision, Tone::Swear) => (
                "Decide essa porra comigo. Bora.",
                &[
                    "Qual é a porra do problema?",
                    "Quais opções, caralho? Fala todas.",
                    "E que merda cada uma traz junto?",
                    "Se der merda, dá pra voltar?",
                    "Decide logo, porra. Qual e por quê?",
                ],
            ),
        }
    }
}

#[derive(Clone, Copy)]
enum Tone {
    Normal,
    Trash,
    Swear,
}

const NOTE_SLOTS: usize = TOTAL_QUESTIONS * Script::ALL.len();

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
    script: Script,
    step: DebugStep,
    just_went_back: bool,
    /// As respostas de todos os roteiros, um depois do outro.
    notes: [String; NOTE_SLOTS],
    /// As anotações como estão agora já foram copiadas.
    copied: bool,
}

impl Default for DebugSession {
    fn default() -> Self {
        Self {
            swearing: false,
            script: Script::Bug,
            step: DebugStep::Inactive,
            just_went_back: false,
            notes: Default::default(),
            copied: false,
        }
    }
}

impl DebugSession {
    pub fn step(&self) -> DebugStep {
        self.step
    }

    pub fn is_active(&self) -> bool {
        self.step != DebugStep::Inactive
    }

    /// Start a new debugging session from the introduction.
    pub fn start(&mut self) {
        self.cancel();
        self.script = Script::Bug;
        self.step = DebugStep::Intro;
        self.just_went_back = false;
    }

    pub fn script(&self) -> Script {
        self.script
    }

    /// Troca o roteiro; só na introdução, antes das perguntas.
    pub fn choose(&mut self, script: Script) -> bool {
        if self.step != DebugStep::Intro || self.script == script {
            return false;
        }
        self.script = script;
        self.just_went_back = false;
        true
    }

    /// Onde a resposta da pergunta atual é guardada; muda com o roteiro.
    pub fn note_slot(&self) -> Option<usize> {
        match self.step {
            DebugStep::Question(i) => Some(self.script as usize * TOTAL_QUESTIONS + i),
            _ => None,
        }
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
        if self.step == DebugStep::Inactive {
            self.cancel();
        }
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
        self.notes = Default::default();
        self.copied = false;
    }

    pub fn note(&self, question: usize) -> &str {
        self.notes.get(question).map_or("", String::as_str)
    }

    pub fn set_note(&mut self, question: usize, text: &str) {
        if let Some(note) = self.notes.get_mut(question) {
            if note != text {
                *note = text.to_string();
                self.copied = false;
            }
        }
    }

    /// As respostas prontas para uma issue; `None` se nada foi anotado.
    pub fn markdown(&self) -> Option<String> {
        let mut sections = Vec::new();
        for (script, notes) in Script::ALL
            .into_iter()
            .zip(self.notes.chunks(TOTAL_QUESTIONS))
        {
            let mut section = String::new();
            for (question, note) in script.lines(Tone::Normal).1.iter().zip(notes) {
                let note = note.trim();
                if !note.is_empty() {
                    let note = note.replace("\r\n", "\n");
                    section.push_str(&format!("\n**{question}**\n\n{note}\n"));
                }
            }
            if !section.is_empty() {
                sections.push(format!("{}\n{section}", script.heading()));
            }
        }
        (!sections.is_empty()).then(|| sections.join("\n"))
    }

    pub fn mark_copied(&mut self) {
        self.copied = true;
    }

    pub fn copied(&self) -> bool {
        self.copied
    }

    /// Encerrar agora perderia anotações que não foram copiadas?
    pub fn has_unsaved_notes(&self) -> bool {
        !self.copied && self.markdown().is_some()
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
        let tone = match (trash_mode, self.swearing) {
            (false, _) => Tone::Normal,
            (true, false) => Tone::Trash,
            (true, true) => Tone::Swear,
        };
        let (intro, questions) = self.script.lines(tone);
        match self.step {
            DebugStep::Inactive => None,
            DebugStep::Intro => Some(intro),
            DebugStep::Question(i) => questions.get(i).copied(),
            DebugStep::Conclusion => Some(match tone {
                Tone::Swear => CONCLUSION_SWEAR,
                Tone::Trash => CONCLUSION_TRASH,
                Tone::Normal => CONCLUSION_NORMAL,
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
    fn notes_become_markdown_with_only_the_answered_questions() {
        let mut s = DebugSession {
            swearing: true,
            ..DebugSession::default()
        };
        s.start();
        assert_eq!(s.markdown(), None);
        s.set_note(2, "   \r\n ");
        assert_eq!(s.markdown(), None, "só espaços não é resposta");
        s.set_note(1, "  Erro 500\r\nsó na segunda vez\r\n");
        s.set_note(0, "Salvar o pedido");
        // As perguntas saem no texto neutro, para poder colar numa issue.
        assert_eq!(
            s.markdown().as_deref(),
            Some(
                "## Debug com o Jorge\n\n\
                 **O que você esperava que acontecesse?**\n\nSalvar o pedido\n\n\
                 **E o que aconteceu de verdade?**\n\nErro 500\nsó na segunda vez\n"
            )
        );
        s.set_note(99, "não existe");
    }

    #[test]
    fn notes_survive_navigation_and_end_with_the_session() {
        let mut s = DebugSession::default();
        s.start();
        s.next();
        s.set_note(0, "resposta");
        s.next();
        s.back();
        assert_eq!(s.note(0), "resposta");
        s.cancel();
        assert_eq!(s.note(0), "", "cancelar apaga");
        s.start();
        s.set_note(0, "outra");
        while s.is_active() {
            s.next();
        }
        assert_eq!(s.note(0), "", "concluir apaga");
    }

    #[test]
    fn only_notes_changed_since_the_copy_are_at_risk() {
        let mut s = DebugSession::default();
        s.start();
        assert!(!s.has_unsaved_notes());
        s.set_note(0, "a");
        assert!(s.has_unsaved_notes());
        s.mark_copied();
        assert!(s.copied() && !s.has_unsaved_notes());
        s.set_note(0, "a");
        assert!(!s.has_unsaved_notes(), "o mesmo texto não é mudança");
        s.set_note(0, "ab");
        assert!(!s.copied() && s.has_unsaved_notes());
        s.set_note(0, "");
        assert!(!s.has_unsaved_notes());
    }

    #[test]
    fn each_script_walks_its_own_questions_in_every_tone() {
        let mut seen = std::collections::HashSet::new();
        for script in Script::ALL {
            for (trash, swearing) in [(false, false), (true, false), (true, true)] {
                let mut s = DebugSession {
                    swearing,
                    ..DebugSession::default()
                };
                s.start();
                assert_eq!(s.script(), Script::Bug, "sempre começa em bug");
                assert_eq!(s.choose(script), script != Script::Bug);
                assert_eq!(s.script(), script);
                for _ in 0..=TOTAL_QUESTIONS {
                    let text = s.text(trash).unwrap();
                    assert!(seen.insert(text), "repetida: {text}");
                    if !swearing {
                        let lower = text.to_lowercase();
                        for word in ["porra", "merda", "caralho", "bosta", "cagada"] {
                            assert!(!lower.contains(word), "{text}");
                        }
                    }
                    s.next();
                }
                assert_eq!(s.step(), DebugStep::Conclusion);
            }
        }
    }

    #[test]
    fn the_script_changes_only_in_the_introduction() {
        let mut s = DebugSession::default();
        assert!(!s.choose(Script::Review), "sem sessão");
        s.start();
        assert!(s.choose(Script::Review));
        s.next();
        assert!(!s.choose(Script::Decision));
        assert_eq!(s.script(), Script::Review);
        s.back();
        assert!(s.choose(Script::Decision));
    }

    #[test]
    fn changing_the_script_keeps_the_answers_of_both() {
        let mut s = DebugSession::default();
        s.start();
        s.next();
        s.set_note(s.note_slot().unwrap(), "salvar");
        s.back();
        s.choose(Script::Decision);
        s.next();
        assert_eq!(s.note(s.note_slot().unwrap()), "", "outra pergunta");
        s.set_note(s.note_slot().unwrap(), "qual banco usar");
        let text = s.markdown().unwrap();
        assert_eq!(
            text,
            "## Debug com o Jorge\n\n\
             **O que você esperava que acontecesse?**\n\nsalvar\n\n\
             ## Decisão técnica com o Jorge\n\n\
             **Que problema você precisa resolver?**\n\nqual banco usar\n"
        );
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
