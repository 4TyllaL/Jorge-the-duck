# Peso e poses do pato: plano de implementação

> **For agentic workers:** REQUIRED SUB-SKILL: superpowers:executing-plans (execução nesta sessão). Steps use `- [ ]`.

**Goal:** Poses desenhadas e gravidade na interação com o pato.

**Architecture:** `sprite.rs` compõe pose + cara; `duck.rs` escolhe pose e cara pelo tempo; `physics.rs` cuida de gravidade, quique e balanço; `window.rs` liga os três.

**Tech Stack:** Rust, windows-sys, sem dependências novas.

**Spec:** `docs/superpowers/specs/2026-12-22-peso-e-poses-do-pato-design.md`

## Global Constraints
- Nenhuma reamostragem de pixels: só deslocamentos inteiros de pixel lógico.
- Sprite 36x32; paleta atual.
- `duck.rs` e `physics.rs` sem Win32, testes antes do código.
- O projeto não é um repositório git: sem passos de commit.

## Review Focus
- Solto abaixo do chão (em cima da barra de tarefas): sobe para o chão, sem quicar para sempre. (Task 2)
- Agarrado no meio da queda: para na hora e fica pendurado. (Tasks 2 e 3)
- `dt` enorme (PC travou): não atravessa o chão. (Task 2)
- Escondido ou DPI trocado durante a queda: volta apoiado no chão. (Task 4)
- Arremesso muito forte para cima: não sai do topo do monitor. (Task 2)

---

### Task 1: Poses (`src/sprite.rs`)
**Produces:**
- `enum Pose { Stand, Breathe, Press1, Press2, Press3, Grabbed, HangA, HangB, Fall, Land }`
- `enum Face { Normal, Blink, Curious, Annoyed, Angry, Exhausted, Startled }`
- `fn compose(pose: Pose, face: Face) -> [[u8; SPRITE_W]; SPRITE_H]`

Regras: `Press*` têm olhos próprios (ignoram `face`). No ar (`Grabbed`, `HangA`, `HangB`, `Fall`) o corpo sobe 3 linhas, aparecem pés laranja e não há sombra `G`.

- [ ] Testes: `airborne_poses_have_feet_and_no_shadow`, `hang_frames_differ_only_in_feet`, `press_stages_get_progressively_flatter`, `grounded_poses_rest_on_row_29`.
- [ ] `cargo test sprite` falha; implementar; passa.
- [ ] Gerar `target/duck_poses.bmp` com todas as poses (teste que escreve a folha).
- [ ] **Parada:** o usuário aprova o desenho.

### Task 2: Gravidade (`src/physics.rs`)
**Produces:**
- `DuckPhysics::{new(x, y), grab(), drag_step(x, y, dx, dt), release(vx, vy), hop(), step(StepCtx) -> StepOut}`; campos `x, y, airborne, lean`
- `StepCtx { dt: f32, dragging: bool, bounds: Bounds, win_w: f32, sole_px: f32, scale: f32 }` (chão: `y = bounds.bottom - sole_px`)
- `StepOut { moved: bool, active: bool, impact: Option<f32>, settled: bool }` (`impact` em 0..1)

Valores: gravidade 2600·(scale/4) px/s²; velocidade máxima 2600; quica se bater acima de 420 px/s, devolvendo 0,38; atrito de `vx` no toque 0,55; `dt` limitado a 0,05.

- [ ] Testes: `release_midair_falls_and_settles_on_floor`, `high_drop_bounces_then_settles`, `release_below_floor_snaps_up`, `grab_midair_stops_motion`, `huge_dt_never_crosses_floor`, `upward_throw_stays_below_top`, `lean_opposes_drag_direction`.
- [ ] Falham; implementar (sai `squash`/`Deform`); passam.

### Task 3: Estados (`src/duck.rs`)
**Consumes:** `Pose`, `Face`.
**Produces:** `current_look(trash) -> (Pose, Face)`, `begin_press`, `begin_drag`, `release_press(was_squeeze, trash)`, `start_fall()`, `land(impact)`, `tick_active(dt, trash) -> (bool, bool)`.

Tempos: Press1 até 0,14 s, Press2 até 0,40 s, depois Press3. `Grabbed` 0,18 s, depois `HangA`/`HangB` a cada 0,16 s. Soltar aperto: `Fall` 0,09 s, `Land` 0,08 s. Pouso: `impact > 0.6` usa `Press2` 0,12 s; senão `Land` 0,10 s. Irritação inalterada.

- [ ] Testes: `press_goes_through_three_stages`, `drag_startles_then_dangles`, `fall_then_hard_landing_then_idle`, `trash_face_survives_airborne`; adaptar os antigos.
- [ ] Falham; implementar; passam.

### Task 4: Ligar na janela (`src/window.rs`, `src/tray.rs`)
**Consumes:** tudo acima.
- [ ] `render_duck`: `compose` + inclinação por linha com `round()`; remover `Frame`, `Deform` e `draw_frame_deformed_bgra`.
- [ ] `sole_px = (PAD_LOG_Y + 31) * pixel_scale`; abrir, "Resetar posição", mostrar, DPI e mudança da barra deixam o pato no chão.
- [ ] Salvar posição quando `settled`; clique rápido chama `hop()`; som quando `impact > 0.35`.
- [ ] `cargo test` e `cargo build --release` sem erros nem avisos novos.
- [ ] Teste no app real: apertar, arrastar, arremessar, soltar do alto e sobre a barra.
