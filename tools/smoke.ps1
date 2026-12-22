<#
.SYNOPSIS
  Smoke test do Jorge the Duck no Windows. Sai com 0 só se tudo passar.

.DESCRIPTION
  Precisa de uma sessão interativa e desbloqueada (não roda em CI headless; em
  CI use `cargo test`). Usa um APPDATA temporário e uma chave de Registro
  isolada: sua configuração e sua inicialização automática não são tocadas.

  Sem parâmetros: usa o teclado por alguns segundos, nunca o mouse.
  -Gestures: também arrasta, arremessa e aperta com o mouse de verdade. Não
  mexa no mouse durante a execução (se mexer, essa parte falha e para).

  Cada linha é PASS, FAIL (com o motivo) ou SKIP.
#>
param(
    [string]$Exe = "$PSScriptRoot\..\target\release\jorge-the-duck.exe",
    [switch]$Gestures
)
$ErrorActionPreference = "Stop"
$Exe = (Resolve-Path $Exe).Path
if (Get-Process jorge-the-duck -ErrorAction SilentlyContinue) {
    Write-Output "FAIL preparo: feche o Jorge antes de rodar o smoke test."
    exit 2
}

Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @'
using System; using System.Runtime.InteropServices;
public static class J {
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
  [StructLayout(LayoutKind.Sequential)] public struct PT { public int X, Y; }
  [StructLayout(LayoutKind.Sequential)] public struct NID { public int size; public IntPtr hwnd; public uint id; public Guid guid; }
  [DllImport("user32.dll", CharSet=CharSet.Unicode, EntryPoint="FindWindowW")] public static extern IntPtr Find(string c, IntPtr t);
  [DllImport("user32.dll", CharSet=CharSet.Unicode, EntryPoint="FindWindowW")] public static extern IntPtr FindTitled(string c, string t);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern uint RegisterWindowMessageW(string s);
  [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern int GetWindowLongW(IntPtr h, int i);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool AllowSetForegroundWindow(int pid);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern bool GetCursorPos(out PT p);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, uint d, UIntPtr e);
  [DllImport("user32.dll")] public static extern void keybd_event(byte v, byte s, uint f, UIntPtr e);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("shell32.dll")] public static extern int Shell_NotifyIconGetRect(ref NID id, out RECT r);
}
'@
[J]::SetProcessDPIAware() | Out-Null
Add-Type -TypeDefinition (Get-Content "$PSScriptRoot\uia.cs" -Raw -Encoding UTF8)

$script:failed = 0; $script:proc = $null; $script:last = $null
function Pump($ms) { $sw = [Diagnostics.Stopwatch]::StartNew(); do { [Windows.Forms.Application]::DoEvents(); Start-Sleep -Milliseconds 10 } while ($sw.ElapsedMilliseconds -lt $ms) }
# Espera a condição em vez de dormir um tempo fixo.
function Until([scriptblock]$cond, [string]$why, [int]$ms = 4000) {
    $sw = [Diagnostics.Stopwatch]::StartNew()
    while ($sw.ElapsedMilliseconds -lt $ms) { if (& $cond) { return }; Pump 40 }
    throw $why
}
function Assert($ok, [string]$why) { if (-not $ok) { throw $why } }
function Check([string]$name, [scriptblock]$body) {
    try {
        & $body
        # Uma caixa de erro aberta reprova a verificação, mesmo que o resto passe.
        $dialog = [J]::FindTitled('#32770', 'Jorge the Duck')
        if ($dialog -ne [IntPtr]::Zero) {
            $text = (@([Uia]::Find($dialog, 4)) | ForEach-Object { $_.Name } | Where-Object { $_ }) -join ' | '
            [J]::PostMessageW($dialog, 0x10, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null
            throw "o Jorge mostrou um erro: $text"
        }
        Write-Output "PASS $name"
    }
    catch { $script:failed++; Write-Output "FAIL $name -- $($_.Exception.Message)" }
}
function Duck { [J]::Find('JorgeTheDuckWindow', [IntPtr]::Zero) }
function Bubble { [J]::Find('JorgeTheDuckBubble', [IntPtr]::Zero) }
function Panel { [J]::Find('JorgeTheDuckPanel', [IntPtr]::Zero) }
function Menu { [J]::Find('#32768', [IntPtr]::Zero) }
function Send($msg, $w = 0, $l = 0) { [J]::PostMessageW((Duck), $msg, [IntPtr]$w, [IntPtr]$l) | Out-Null }
function Cmd($id) { Send 0x111 $id }
function Rect($h) { $r = New-Object J+RECT; [J]::GetWindowRect($h, [ref]$r) | Out-Null; $r }
function Visible($h) { $h -ne [IntPtr]::Zero -and [J]::IsWindowVisible($h) }
function Element($h) { [Uia]::From($h) }
function Said { if (Visible (Bubble)) { (Element (Bubble)).Name } else { '' } }
function Controls($h) { @([Uia]::Find($h, 2)) }
function Control($h, $name) {
    $all = Controls $h
    $found = $all | Where-Object { $_.Name -eq $name } | Select-Object -First 1
    Assert $found "controle '$name' não exposto (há: $(($all | ForEach-Object { $_.Name }) -join ', '); texto: $(Said); janela visível=$(Visible $h); pato visível=$(Visible (Duck)))"
    $found
}
function Config($key) { $line = Get-Content $script:cfg | Where-Object { $_ -like "$key=*" }; ($line -split '=', 2)[1] }
function Key($vk) { [J]::keybd_event($vk, 0, 0, [UIntPtr]::Zero); [J]::keybd_event($vk, 0, 2, [UIntPtr]::Zero); Pump 120 }
function Activate-Sentinel {
    [J]::keybd_event(0x12, 0, 0, [UIntPtr]::Zero)
    [J]::SetForegroundWindow($script:sentinel.Handle) | Out-Null
    [J]::keybd_event(0x12, 0, 2, [UIntPtr]::Zero)
    Until { [J]::GetForegroundWindow() -eq $script:sentinel.Handle } "não consegui deixar a janela de teste em primeiro plano (há alguém usando o PC?)"
}
function Focus-Kept($when) { Pump 150; Assert ([J]::GetForegroundWindow() -eq $script:sentinel.Handle) "o foco saiu do outro aplicativo $when" }
function Open-Panel {
    [J]::AllowSetForegroundWindow($script:proc.Id) | Out-Null
    Send 0x8001 0 0x204; Send 0x8001 0 0x7B
    Until { Visible (Panel) } "o painel não abriu"
    Until { (Controls (Panel)).Count -ge 15 } "o painel não expôs os controles"
}
function Focused { [Uia]::FocusedName() }
function Tray-Registered {
    $id = New-Object J+NID; $id.size = [Runtime.InteropServices.Marshal]::SizeOf($id); $id.hwnd = Duck; $id.id = 1
    $r = New-Object J+RECT
    [J]::Shell_NotifyIconGetRect([ref]$id, [ref]$r) -eq 0
}
function Start-Jorge {
    $script:proc = Start-Process $Exe -PassThru
}

# --- mouse (só com -Gestures)
function Set-Mouse($x, $y) {
    if ($script:last) {
        $p = New-Object J+PT; [J]::GetCursorPos([ref]$p) | Out-Null
        if ([Math]::Abs($p.X - $script:last[0]) -gt 4 -or [Math]::Abs($p.Y - $script:last[1]) -gt 4) { throw "o mouse foi mexido durante o teste" }
    }
    [J]::SetCursorPos([int]$x, [int]$y) | Out-Null
    $script:last = @([int]$x, [int]$y)
}
function Move-Mouse($x, $y, $ms) {
    $from = $script:last; $sw = [Diagnostics.Stopwatch]::StartNew()
    while ($sw.ElapsedMilliseconds -lt $ms) { $t = $sw.ElapsedMilliseconds / $ms; Set-Mouse ($from[0] + ($x - $from[0]) * $t) ($from[1] + ($y - $from[1]) * $t); Pump 8 }
    Set-Mouse $x $y; Pump 8
}
function Down { [J]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero) }
function Up { [J]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero) }
# A janela mede 60x54 pixels lógicos; o corpo fica no meio, perto da base.
function Body { $r = Rect (Duck); $k = ($r.R - $r.L) / 60; @([int](($r.L + $r.R) / 2), [int]($r.T + 28 * $k)) }
function Grab { $script:last = $null; $c = Body; Set-Mouse $c[0] $c[1]; Pump 120; Down; Pump 40 }
function Settle {
    $script:prev = $null
    Until { $r = Rect (Duck); $now = "$($r.L),$($r.T)"; $same = $now -eq $script:prev; $script:prev = $now; if (-not $same) { Pump 200 }; $same } "o pato não assentou" 8000
}
# Primeira linha com o contorno do pato: a altura da cabeça, vista na tela.
function Crown {
    $r = Rect (Duck); $w = $r.R - $r.L; $h = $r.B - $r.T
    $bmp = New-Object Drawing.Bitmap($w, $h); $g = [Drawing.Graphics]::FromImage($bmp)
    $g.CopyFromScreen($r.L, $r.T, 0, 0, $bmp.Size); $g.Dispose()
    # A ponta do balão entra na margem de cima da janela e tem a mesma cor do
    # contorno: a busca começa abaixo dele.
    $top = if (Visible (Bubble)) { [Math]::Max(0, (Rect (Bubble)).B - $r.T) } else { 0 }
    try {
        for ($y = $top; $y -lt $h; $y++) { for ($x = 0; $x -lt $w; $x += 2) { $c = $bmp.GetPixel($x, $y); if ($c.R -eq 59 -and $c.G -eq 35 -and $c.B -eq 20) { return $y } } }
        throw "não achei o pato na tela"
    } finally { $bmp.Dispose() }
}

$tmp = Join-Path $env:TEMP ("duck-smoke-" + [guid]::NewGuid().ToString("N"))
$script:cfg = Join-Path $tmp "JorgeTheDuck\config.cfg"
New-Item -ItemType Directory -Force (Split-Path $script:cfg) | Out-Null
$area = [Windows.Forms.Screen]::PrimaryScreen.WorkingArea
[IO.File]::WriteAllText($script:cfg, "x=$([int]($area.Width / 2))`ny=$($area.Height - 300)`nbehavior=statue`nsize=medium`nvisible=true`nalways_on_top=true`n")

# Faz o papel do "outro aplicativo" e de fundo liso para medir pixels.
$script:sentinel = New-Object Windows.Forms.Form
$sentinel.Text = 'smoke: outro aplicativo'; $sentinel.FormBorderStyle = 'None'; $sentinel.StartPosition = 'Manual'
$sentinel.Bounds = $area; $sentinel.BackColor = [Drawing.Color]::FromArgb(232, 232, 232); $sentinel.ShowInTaskbar = $false
# Sem cobrir a tela inteira, senão o Jorge entende "tela cheia" e se esconde.
$sentinel.Height = $area.Height - 2; $sentinel.Top = $area.Top + 2

$oldAppData = $env:APPDATA
. "$PSScriptRoot\test-registry.ps1"
try {
    $sentinel.Show(); Activate-Sentinel
    $env:APPDATA = $tmp
    Enter-TestRegistry $Exe

    Check "inicialização: janela visível, sem ativação e com nome" {
        Start-Jorge
        Until { Visible (Duck) } "a janela do pato não apareceu"
        $ex = [J]::GetWindowLongW((Duck), -20)
        Assert ($ex -band 0x08000000) "falta WS_EX_NOACTIVATE"
        Assert ($ex -band 0x00080000) "falta WS_EX_LAYERED"
        Assert ((Element (Duck)).Name -eq 'Jorge the Duck') "nome UIA inesperado"
    }
    Check "foco: abrir o Jorge não tira o foco" { Focus-Kept "ao abrir" }
    Check "instância única: a segunda sai sozinha" {
        $second = Start-Process $Exe -PassThru
        Assert ($second.WaitForExit(4000)) "a segunda instância ficou aberta"
        Assert (-not $script:proc.HasExited) "a primeira instância morreu"
    }
    Check "bandeja: ícone registrado" { Until { Tray-Registered } "o ícone não está na bandeja" }
    Check "bandeja: aviso de Explorer reiniciado é tratado" {
        Send ([J]::RegisterWindowMessageW('TaskbarCreated'))
        Pump 300
        Assert (-not $script:proc.HasExited) "o app caiu"
        Assert (Tray-Registered) "o ícone sumiu"
    }
    Check "balão: fala com texto acessível, sem tirar o foco" {
        Cmd 1001
        Until { Said } "o balão não apareceu"
        Focus-Kept "ao falar"
    }
    Check "debug: botões expostos e acionáveis por UI Automation" {
        Cmd 1015
        Until { (Said) -match 'explica esse problema' } "introdução não apareceu"
        $next = Controls (Bubble) | Where-Object { $_.Name -match '^(Come|Pr)' } | Select-Object -First 1
        Assert $next "botão de avançar não exposto"
        # get_Type() em vez de .Type: o PowerShell engole o erro de uma propriedade.
        $kind = $next.get_Type()
        Assert ($kind -eq 'Button') "avançar não é botão: $kind"
        $next.Invoke()
        Until { (Said) -match '^1/5:' } "Invoke não avançou para 1/5"
        (Controls (Bubble) | Where-Object { $_.Name -match '^Pr' } | Select-Object -First 1).Invoke()
        Until { (Said) -match '^2/5:' } "Invoke não avançou para 2/5"
        (Control (Bubble) 'Pergunta anterior').Invoke()
        Until { (Said) -match '^1/5:' } "não voltou para 1/5"
        Focus-Kept "ao usar os botões do balão"
        (Control (Bubble) 'Fechar Modo Debug').Invoke()
        Until { -not (Visible (Bubble)) } "o balão não fechou"
    }
    # Se o teste anterior falhar no meio, o Modo Debug não pode vazar para os próximos.
    Cmd 1018
    Check "painel: controles com nome, função e estado" {
        Activate-Sentinel; Open-Panel
        $kinds = @{}; Controls (Panel) | ForEach-Object { $kinds[$_.Name] = $_.Type }
        foreach ($n in 'Falar comigo', 'Modo Debug', 'Voltar ao canto', 'Sair') { Assert ($kinds[$n] -eq 'Button') "'$n' não é botão: $($kinds[$n])" }
        foreach ($n in 'Modo Trash', 'Som', 'Sempre no topo', 'Mostrar Jorge') { Assert ($kinds[$n] -eq 'CheckBox') "'$n' não é caixa de seleção: $($kinds[$n])" }
        foreach ($n in 'Tamanho: Pequeno', 'Comportamento: Explorador') { Assert ($kinds[$n] -eq 'RadioButton') "'$n' não é opção: $($kinds[$n])" }
        Assert ((Control (Panel) 'Sempre no topo').Checked) "'Sempre no topo' deveria estar marcado"
        Assert (-not (Control (Panel) 'Som').Checked) "'Som' deveria estar desmarcado"
        Assert ((Control (Panel) 'Tamanho: Médio').Selected) "'Médio' deveria estar escolhido"
        Assert (-not (Control (Panel) 'Tamanho: Grande').Selected) "'Grande' não deveria estar escolhido"
    }
    Check "teclado: Tab, Shift+Tab, setas, Espaço e Enter no painel" {
        Until { [J]::GetForegroundWindow() -eq (Panel) } "o painel não está em primeiro plano"
        Assert ((Focused) -eq 'Falar comigo') "foco inicial: $(Focused)"
        Key 0x09; Assert ((Focused) -eq 'Modo Debug') "Tab foi para: $(Focused)"
        [J]::keybd_event(0x10, 0, 0, [UIntPtr]::Zero); Key 0x09; [J]::keybd_event(0x10, 0, 2, [UIntPtr]::Zero); Pump 100
        Assert ((Focused) -eq 'Falar comigo') "Shift+Tab foi para: $(Focused)"
        Key 0x26; Assert ((Focused) -eq 'Sair') "seta para cima não deu a volta: $(Focused)"
        Key 0x28; Assert ((Focused) -eq 'Falar comigo') "seta para baixo não deu a volta: $(Focused)"
        for ($i = 0; $i -lt 20 -and (Focused) -ne 'Som'; $i++) { Key 0x09 }
        Assert ((Focused) -eq 'Som') "Tab não chegou em 'Som'"
        Key 0x20
        Until { (Config 'sound_enabled') -eq 'true' } "Espaço não ligou o Som"
        Until { -not (Visible (Panel)) } "o painel não fechou após escolher"
        Focus-Kept "depois de escolher pelo teclado"
        Open-Panel; Until { (Focused) -eq 'Falar comigo' } "sem foco ao reabrir"
        for ($i = 0; $i -lt 20 -and (Focused) -ne 'Som'; $i++) { Key 0x09 }
        Assert ((Control (Panel) 'Som').Checked) "o estado exposto não mudou"
        Key 0x0D
        Until { (Config 'sound_enabled') -eq 'false' } "Enter não desligou o Som"
    }
    Check "teclado: Esc fecha o painel e devolve o foco" {
        Activate-Sentinel; Open-Panel
        Until { [J]::GetForegroundWindow() -eq (Panel) } "o painel não está em primeiro plano"
        Key 0x1B
        Until { -not (Visible (Panel)) } "Esc não fechou"
        Focus-Kept "depois do Esc no painel"
    }
    Check "leitor de tela: escolher opção por UI Automation muda o app" {
        Activate-Sentinel; Open-Panel
        $before = (Rect (Duck)).R - (Rect (Duck)).L
        (Control (Panel) 'Tamanho: Grande').Select()
        Until { (Config 'size') -eq 'large' } "o tamanho não foi salvo"
        Assert (((Rect (Duck)).R - (Rect (Duck)).L) -gt $before) "o pato não cresceu"
        Cmd 1010; Until { (Config 'size') -eq 'medium' } "não voltou ao médio"
    }
    Check "menu nativo: abre por teclado, tem as opções e Esc devolve o foco" {
        Activate-Sentinel
        [J]::AllowSetForegroundWindow($script:proc.Id) | Out-Null
        Send 0x8001 0 0x401
        Until { Visible (Menu) } "o menu não abriu"
        $items = @([Uia]::Find((Menu), 4) | ForEach-Object { $_.Name -replace '\t.*$', '' })
        foreach ($n in 'Falar comigo', 'Modo Debug', 'Tamanho', 'Modo Trash', 'Sair') { Assert ($items -contains $n) "o menu não expõe '$n': $($items -join '; ')" }
        Key 0x1B
        Until { -not (Visible (Menu)) } "Esc não fechou o menu"
        Focus-Kept "depois do Esc no menu"
    }
    Check "esconder e mostrar" {
        Cmd 1005; Until { -not (Visible (Duck)) } "não escondeu"
        Cmd 1005; Until { Visible (Duck) } "não voltou"
    }

    $names = "arrastar e soltar", "arremesso", "quique na borda", "apertar e voltar", "gesto interrompido", "clique não tira o foco"
    if (-not $Gestures) {
        foreach ($n in $names) { Write-Output "SKIP gesto: $n -- rode com -Gestures (usa o seu mouse)" }
    } else {
        $start = New-Object J+PT; [J]::GetCursorPos([ref]$start) | Out-Null
        Activate-Sentinel; Settle
        $floor = (Rect (Duck)).T
        Check "gesto: arrastar e soltar (segue o mouse, cai no chão, salva)" {
            Grab; $c = Body; $x0 = (Rect (Duck)).L
            Move-Mouse ($c[0] - 200) ($c[1] - 200) 500; Pump 100
            $r = Rect (Duck)
            Assert ([Math]::Abs($r.L - ($x0 - 200)) -le 8 -and $r.T -lt $floor - 150) "não seguiu o mouse: $($r.L),$($r.T)"
            Pump 300; Up; Settle
            Assert ((Rect (Duck)).T -eq $floor) "não voltou ao chão"
            Until { [Math]::Abs([int](Config 'x') - (Rect (Duck)).L) -le 2 } "a posição não foi salva"
        }
        Check "gesto: arremesso continua depois de soltar e desacelera" {
            Grab; $c = Body; Move-Mouse ($c[0] - 60) ($c[1] - 150) 300; Pump 200
            Move-Mouse ($c[0] + 160) ($c[1] - 190) 90; Up
            $released = (Rect (Duck)).L; Settle
            Assert ((Rect (Duck)).L -gt $released + 100) "parou onde foi solto ($released -> $((Rect (Duck)).L))"
            Assert ((Rect (Duck)).T -eq $floor) "não assentou no chão"
        }
        Check "gesto: quica na borda direita e fica na tela" {
            Grab; Move-Mouse ($area.Right - 400) ($area.Bottom - 350) 400; Pump 200
            Move-Mouse ($area.Right - 40) ($area.Bottom - 400) 100; Up
            $max = 0; $sw = [Diagnostics.Stopwatch]::StartNew()
            while ($sw.ElapsedMilliseconds -lt 2000) { $x = (Rect (Duck)).L; if ($x -gt $max) { $max = $x }; Pump 12 }
            Settle
            $r = Rect (Duck); $margin = ($r.R - $r.L) * 16 / 60
            Assert ($r.R - $margin -le $area.Right + 1) "ficou fora da tela"
            Assert ($max - $r.L -gt 20) "não houve quique (máximo $max, final $($r.L))"
        }
        Check "gesto: apertar achata e soltar recupera" {
            Cmd 1007; Settle; $rest = Crown
            Grab; Until { (Crown) -ge $rest + 8 } "a cabeça não desceu ao apertar" 2000
            Up; Until { [Math]::Abs((Crown) - $rest) -le 5 } "não voltou à forma" 4000
        }
        Check "gesto: esconder no meio do arrasto não trava" {
            Grab; $c = Body; Move-Mouse ($c[0] - 150) ($c[1] - 150) 250; Cmd 1005
            Until { -not (Visible (Duck)) } "não escondeu"
            Up; Cmd 1005; Until { Visible (Duck) } "não voltou"; Settle
            Assert ((Rect (Duck)).T -eq $floor) "ficou no ar"
            $x0 = (Rect (Duck)).L; Grab; $c = Body; Move-Mouse ($c[0] - 100) $c[1] 250
            Assert ((Rect (Duck)).L -lt $x0 - 50) "não arrasta mais"
            Up; Settle
        }
        Check "gesto: clique no pato não tira o foco" {
            Activate-Sentinel; Grab; Up; Focus-Kept "ao clicar no pato"
        }
        Up
        [J]::SetCursorPos($start.X, $start.Y) | Out-Null
    }

    Check "encerramento: sai com código 0 e sem processo órfão" {
        Cmd 1008
        Assert ($script:proc.WaitForExit(4000)) "não saiu"
        Assert ($script:proc.ExitCode -eq 0) "código $($script:proc.ExitCode)"
        Assert (-not (Get-Process jorge-the-duck -ErrorAction SilentlyContinue)) "sobrou processo"
    }
    Check "configuração corrompida: avisa e guarda cópia" {
        [IO.File]::WriteAllText($script:cfg, "<<lixo>>")
        Start-Jorge
        Until { [J]::FindTitled('#32770', 'Jorge the Duck') -ne [IntPtr]::Zero } "sem aviso"
        $backup = [IO.Path]::ChangeExtension($script:cfg, 'cfg.invalido')
        Assert ((Get-Content $backup -Raw) -eq "<<lixo>>") "cópia não guardada"
        [J]::PostMessageW([J]::FindTitled('#32770', 'Jorge the Duck'), 0x10, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null
        Until { [J]::FindTitled('#32770', 'Jorge the Duck') -eq [IntPtr]::Zero } "o aviso não fechou"
        Cmd 1008
        Assert ($script:proc.WaitForExit(4000)) "não saiu depois do aviso"
    }
}
catch { $script:failed++; Write-Output "FAIL preparo -- $($_.Exception.Message)" }
finally {
    $env:APPDATA = $oldAppData
    if ($script:proc -and -not $script:proc.HasExited) { Stop-Process -Id $script:proc.Id -Force }
    $sentinel.Close(); $sentinel.Dispose()
    Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue
    if (-not (Exit-TestRegistry)) { $script:failed++; Write-Output "FAIL a sua entrada de inicialização mudou durante o teste" }
}
if ($script:failed) { Write-Output "SMOKE: $($script:failed) falha(s)"; exit 1 }
Write-Output "SMOKE: tudo passou"
exit 0
