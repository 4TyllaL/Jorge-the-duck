use crate::duck::IrritationTier;

/// Falas do Modo Normal: um pato de debug gentil. Só quando você chama.
const NORMAL_TALK: &[&str] = &[
    "Quack! Me conta o que era pra acontecer.",
    "Tô ouvindo. Começa do começo.",
    "E o que acontece de verdade?",
    "Você leu a mensagem de erro inteira?",
    "O que mudou desde que funcionava?",
    "Explica essa linha pra mim, devagar.",
    "Tem certeza desse valor? Imprime ele.",
    "Dá pra reproduzir? Então já é meio caminho.",
    "Hmm... e se a sua suposição estiver errada?",
    "Respira. Bug também cansa.",
    "Vai dar certo. Um passo de cada vez.",
    "Bebeu água hoje? Pergunta de pato.",
    "Testa a menor parte primeiro.",
    "Salvou o arquivo? Só conferindo. Quack.",
];

const NORMAL_SQUEEZE: &[&str] = &[
    "QUACK!",
    "Iiih, apertou o pato.",
    "Ei! Sou de borracha, não de ferro.",
    "Faz cócega!",
    "Achou o bug aí dentro?",
    "Pode apertar, eu aguento. Quase.",
    "Desestressou? Então bora.",
    "Piii!",
    "Isso foi um abraço, né?",
];

/// Modo Padrinho: calmo, formal e cheio de favores a cobrar.
const GODFATHER_TALK: &[&str] = &[
    "Você vem à minha lagoa pedir um favor.",
    "Senta. Me conta quem fez isso com o seu código.",
    "Vou fazer ao bug uma proposta irrecusável.",
    "Esse null... ele não é da família.",
    "Um dia vou te pedir um favor: escreve os testes.",
    "Nunca vá contra a família. Nem contra a main.",
    "Não é pessoal. É code review.",
    "O log falou. O log sempre fala.",
    "Quem fez esse deploy na sexta? Quero nomes.",
    "Essa função sabe demais. Divide ela.",
    "Deixa o bug. Leva o pão.",
    "Respeito se conquista. Cobertura também.",
];

const GODFATHER_SQUEEZE: &[&str] = &[
    "Cuidado com o terno.",
    "Você me aperta na minha própria casa?",
    "Isso é falta de respeito. Quack.",
    "O charuto, criatura. O charuto.",
    "Vou lembrar desse abraço.",
    "Amassou a rosa. A família vai saber.",
];

/// Modo Trash, por nível de irritação.
const TRASH_LOW: &[&str] = &[
    "Ih, lá vem.",
    "Fala, campeão do bug.",
    "Deixa eu adivinhar: 'na minha máquina funciona'.",
    "Que foi que você quebrou agora?",
    "Pode falar. Infelizmente eu escuto.",
    "Você testou antes de vir aqui? Claro que não.",
    "Mais um console.log e a gente chama de arquitetura.",
    "Manda. Meu dia já tava bom demais.",
];

const TRASH_MEDIUM: &[&str] = &[
    "De novo, irmão?",
    "É o mesmo bug, né? É o mesmo bug.",
    "Você não lê o erro, mas lê minha paciência acabando.",
    "Commit com nome 'agora vai' não conta.",
    "Copiou do chat sem ler, foi?",
    "CALMA, EU TÔ AQUI.",
    "Isso aí não é bug, é escolha sua.",
    "Já tentou programar direito?",
];

const TRASH_HIGH: &[&str] = &[
    "VAI DEBUGAR ESSA TRALHA!",
    "EU SOU UM PATO, NÃO UM SÊNIOR!",
    "O ERRO TÁ NA LINHA QUE VOCÊ JURA QUE TÁ CERTA!",
    "PARA DE DAR PUSH NA SEXTA!",
    "VAI APERTAR OUTRA COISA!",
    "ME DEIXA EM PAZ, CRIATURA!",
    "LÊ. A. DOCUMENTAÇÃO.",
];

const TRASH_MAX: &[&str] = &[
    "EU VOU PEDIR DEMISSÃO.",
    "CHAMA O RH. EU TÔ FORA.",
    "MEU EXPEDIENTE ACABOU ONTEM.",
    "PARA DE ME AMASSAR, DESGRAÇA.",
    "rm -rf NA MINHA VIDA, VAI.",
    "SEGMENTATION FAULT NA MINHA ALMA.",
    "FECHA A IDE E VAI DORMIR, PELO AMOR.",
];

/// Modo Trash com "Palavrões" ligado.
const SWEAR_LOW: &[&str] = &[
    "Ih, porra, lá vem.",
    "Que merda você fez agora?",
    "Fala, campeão. Quebrou o quê, caralho?",
    "Bora, desembucha essa bosta.",
    "'Na minha máquina funciona' é o cacete.",
    "Pode falar. Já tô puto de véspera.",
    "Testou antes? Testou porra nenhuma.",
    "Manda a merda. Eu aguento.",
];

const SWEAR_MEDIUM: &[&str] = &[
    "De novo essa porra?",
    "É o mesmo bug, caralho?",
    "Lê o erro, porra. Tá escrito ali.",
    "Commit 'agora vai'? Vai é o caralho.",
    "Copiou sem ler e deu merda, né?",
    "Puta que pariu, programa direito.",
    "Que código do cacete é esse?",
    "CARALHO, EU TÔ AQUI.",
];

const SWEAR_HIGH: &[&str] = &[
    "VAI DEBUGAR ESSA MERDA!",
    "PUTA QUE PARIU, LÊ O LOG!",
    "PARA DE ME APERTAR, CARALHO!",
    "PUSH NA SEXTA É O CU DA COBRA!",
    "EU SOU UM PATO, PORRA, NÃO UM SÊNIOR!",
    "ESSA LINHA TÁ ERRADA PRA CARALHO!",
    "ME ERRA, INFERNO!",
];

const SWEAR_MAX: &[&str] = &[
    "VAI SE FODER, EU PEÇO DEMISSÃO.",
    "FODA-SE ESSE BUG. FODA-SE TUDO.",
    "CHAMA O RH, PORRA. EU TÔ FORA.",
    "PUTA MERDA, ME SOLTA, DESGRAÇA.",
    "rm -rf NESSA BOSTA TODA.",
    "SEGMENTATION FAULT NO CARALHO DA MINHA ALMA.",
    "FECHA ESSA PORRA E VAI DORMIR.",
];

#[derive(Debug, Clone, Default)]
pub struct DialogueState {
    /// Palavrões no Modo Trash.
    pub swearing: bool,
    /// Fala como o Padrinho.
    pub godfather: bool,
    normal_talk_idx: usize,
    normal_squeeze_idx: usize,
    trash_idx: usize,
    last_line: Option<&'static str>,
    current_line: Option<&'static str>,
    /// Remaining display time in seconds (auto-hides after user interaction).
    remaining_secs: f32,
}

impl DialogueState {
    #[cfg(test)]
    pub fn current_line(&self) -> Option<&'static str> {
        self.current_line
    }

    #[cfg(test)]
    pub fn is_visible(&self) -> bool {
        self.current_line.is_some()
    }

    pub fn clear(&mut self) {
        self.current_line = None;
        self.remaining_secs = 0.0;
    }

    fn pick_no_repeat(
        pool: &'static [&'static str],
        idx: &mut usize,
        last: Option<&'static str>,
    ) -> &'static str {
        let len = pool.len();
        let mut choice = pool[*idx % len];
        *idx = idx.wrapping_add(1);
        if len > 1 && Some(choice) == last {
            choice = pool[*idx % len];
            *idx = idx.wrapping_add(1);
        }
        choice
    }

    /// Advance user-triggered talk dialogue.
    pub fn next_talk(&mut self, trash_mode: bool, tier: IrritationTier) -> &'static str {
        let line = if trash_mode {
            let pool = trash_pool(tier, self.swearing);
            Self::pick_no_repeat(pool, &mut self.trash_idx, self.last_line)
        } else {
            let pool = if self.godfather {
                GODFATHER_TALK
            } else {
                NORMAL_TALK
            };
            Self::pick_no_repeat(pool, &mut self.normal_talk_idx, self.last_line)
        };
        self.show(line, 4.2);
        line
    }

    /// Show reaction line after an Anger Mode squeeze release.
    pub fn next_squeeze_reaction(
        &mut self,
        trash_mode: bool,
        tier: IrritationTier,
    ) -> &'static str {
        let line = if trash_mode {
            // Squeezing hits a bit harder in Trash Mode.
            let bumped = match tier {
                IrritationTier::Low => IrritationTier::Medium,
                IrritationTier::Medium => IrritationTier::High,
                IrritationTier::High | IrritationTier::Max => IrritationTier::Max,
            };
            let pool = trash_pool(bumped, self.swearing);
            Self::pick_no_repeat(pool, &mut self.trash_idx, self.last_line)
        } else {
            let pool = if self.godfather {
                GODFATHER_SQUEEZE
            } else {
                NORMAL_SQUEEZE
            };
            Self::pick_no_repeat(pool, &mut self.normal_squeeze_idx, self.last_line)
        };
        self.show(line, 2.9);
        line
    }

    /// Tempo de leitura medido pelo balão.
    pub fn hold_for(&mut self, secs: f32) {
        if self.current_line.is_some() && secs > 0.0 {
            self.remaining_secs = secs;
        }
    }

    fn show(&mut self, line: &'static str, duration_secs: f32) {
        self.last_line = Some(line);
        self.current_line = Some(line);
        self.remaining_secs = duration_secs;
    }

    /// Tick bubble auto-hide countdown.
    /// Returns `(visibility_changed, still_visible)`.
    pub fn tick(&mut self, dt: f32) -> (bool, bool) {
        if self.current_line.is_none() {
            return (false, false);
        }
        self.remaining_secs -= dt;
        if self.remaining_secs <= 0.0 {
            self.clear();
            (true, false)
        } else {
            (false, true)
        }
    }
}

fn trash_pool(tier: IrritationTier, swearing: bool) -> &'static [&'static str] {
    let (clean, dirty) = match tier {
        IrritationTier::Low => (TRASH_LOW, SWEAR_LOW),
        IrritationTier::Medium => (TRASH_MEDIUM, SWEAR_MEDIUM),
        IrritationTier::High => (TRASH_HIGH, SWEAR_HIGH),
        IrritationTier::Max => (TRASH_MAX, SWEAR_MAX),
    };
    if swearing {
        dirty
    } else {
        clean
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starts_silent_with_no_unsolicited_speech() {
        let d = DialogueState::default();
        assert_eq!(d.current_line(), None);
        assert!(!d.is_visible());
    }

    #[test]
    fn normal_mode_speaks_portuguese() {
        let mut d = DialogueState::default();
        assert_eq!(
            d.next_talk(false, IrritationTier::Low),
            "Quack! Me conta o que era pra acontecer."
        );
        assert_eq!(
            d.next_talk(false, IrritationTier::Low),
            "Tô ouvindo. Começa do começo."
        );
        assert_eq!(
            d.next_talk(false, IrritationTier::Low),
            "E o que acontece de verdade?"
        );
    }

    #[test]
    fn trash_mode_escalates_with_irritation() {
        let mut d = DialogueState::default();
        let low = d.next_talk(true, IrritationTier::Low);
        assert!(TRASH_LOW.contains(&low));
        let med = d.next_talk(true, IrritationTier::Medium);
        assert!(TRASH_MEDIUM.contains(&med));
        let high = d.next_talk(true, IrritationTier::High);
        assert!(TRASH_HIGH.contains(&high));
        let max = d.next_talk(true, IrritationTier::Max);
        assert!(TRASH_MAX.contains(&max));
    }

    #[test]
    fn without_the_swearing_option_no_line_swears() {
        let words = [
            "caralho", "merda", "porra", "bosta", "foder", "foda", "puta", "cacete", "cagada",
        ];
        for pool in [
            NORMAL_TALK,
            NORMAL_SQUEEZE,
            GODFATHER_TALK,
            GODFATHER_SQUEEZE,
            TRASH_LOW,
            TRASH_MEDIUM,
            TRASH_HIGH,
            TRASH_MAX,
        ] {
            for line in pool {
                let lower = line.to_lowercase();
                assert!(!words.iter().any(|w| lower.contains(w)), "{line}");
            }
        }
    }

    #[test]
    fn the_godfather_has_his_own_lines() {
        let mut d = DialogueState {
            godfather: true,
            ..DialogueState::default()
        };
        assert!(GODFATHER_TALK.contains(&d.next_talk(false, IrritationTier::Low)));
        assert!(GODFATHER_SQUEEZE.contains(&d.next_squeeze_reaction(false, IrritationTier::Low)));
    }

    #[test]
    fn swearing_only_changes_trash_mode() {
        let mut d = DialogueState {
            swearing: true,
            ..DialogueState::default()
        };
        assert!(SWEAR_LOW.contains(&d.next_talk(true, IrritationTier::Low)));
        assert!(SWEAR_MAX.contains(&d.next_squeeze_reaction(true, IrritationTier::High)));
        assert!(NORMAL_TALK.contains(&d.next_talk(false, IrritationTier::Max)));
    }

    #[test]
    fn bubble_auto_hides_after_duration() {
        let mut d = DialogueState::default();
        d.next_talk(false, IrritationTier::Low);
        let (changed, still) = d.tick(1.0);
        assert!(!changed && still);
        let (changed, still) = d.tick(5.0);
        assert!(changed && !still);
        assert!(!d.is_visible());
    }
}
