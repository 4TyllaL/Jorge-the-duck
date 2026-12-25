<#
.SYNOPSIS
  Exercita o Modo Debug e mede o processo, sem teclado nem mouse.
.DESCRIPTION
  Usa APPDATA temporário e Registro isolado. Exige o Jorge fechado.
  Não substitui smoke.ps1 -Gestures nem os testes com Narrator.
#>
param(
    [string]$Exe = "$PSScriptRoot\..\target\release\jorge-the-duck.exe",
    [ValidateRange(0, 500)][int]$Cycles = 50,
    [ValidateRange(2, 60)][int]$SampleSeconds = 5,
    [switch]$CheckPersistence,
    [switch]$Diagnostics,
    [switch]$CheckMonitors,
    [switch]$GeometryOnly,
    [switch]$CheckMonitorPicker,
    [switch]$CheckNotes,
    [string]$OutputPath = "$PSScriptRoot\..\target\runtime-check.json"
)
$ErrorActionPreference = 'Stop'
$Exe = (Resolve-Path -LiteralPath $Exe).Path
if (Get-Process jorge-the-duck -ErrorAction SilentlyContinue) { throw 'Feche o Jorge antes de rodar esta verificação.' }
if ($GeometryOnly -and -not $CheckMonitors) { throw '-GeometryOnly exige -CheckMonitors' }
if ($CheckMonitorPicker -and -not $CheckMonitors) { throw '-CheckMonitorPicker exige -CheckMonitors' }
Add-Type @'
using System;
using System.Runtime.InteropServices;
using System.Collections.Generic;
public static class RuntimeNative {
  [StructLayout(LayoutKind.Sequential)] public struct Rect { public int Left, Top, Right, Bottom; }
  [StructLayout(LayoutKind.Sequential)] public struct Point { public int X, Y; }
  [StructLayout(LayoutKind.Sequential, CharSet=CharSet.Unicode)] public struct MonitorInfo { public int Size; public Rect Bounds, Work; public uint Flags; [MarshalAs(UnmanagedType.ByValTStr, SizeConst=32)] public string Device; }
  public class MonitorRecord { public string Device; public Rect Work; public uint Dpi; }
  delegate bool MonitorCallback(IntPtr monitor, IntPtr dc, IntPtr rect, IntPtr data);
  delegate bool WindowCallback(IntPtr window, IntPtr data);
  [DllImport("user32.dll")] static extern bool EnumWindows(WindowCallback callback, IntPtr data);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern int GetClassNameW(IntPtr window, System.Text.StringBuilder text, int length);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr window, out uint processId);
  public static IntPtr FindForProcess(string cls, uint processId) {
    IntPtr found = IntPtr.Zero;
    WindowCallback callback = delegate(IntPtr window, IntPtr data) {
      uint pid; GetWindowThreadProcessId(window,out pid);
      if (pid != processId) return true;
      var name = new System.Text.StringBuilder(128); GetClassNameW(window,name,128);
      if (name.ToString() == cls) { found = window; return false; }
      return true;
    };
    EnumWindows(callback,IntPtr.Zero); return found;
  }
  [DllImport("user32.dll")] static extern bool EnumDisplayMonitors(IntPtr dc, IntPtr clip, MonitorCallback callback, IntPtr data);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern bool GetMonitorInfoW(IntPtr monitor, ref MonitorInfo info);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern IntPtr CreateWindowExW(uint ex, string cls, string title, uint style, int x, int y, int w, int h, IntPtr owner, IntPtr menu, IntPtr instance, IntPtr param);
  [DllImport("user32.dll")] static extern bool DestroyWindow(IntPtr window);
  [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr window);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr window, out Rect rect);
  [DllImport("user32.dll")] public static extern bool GetCursorPos(out Point point);
  [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr window, IntPtr after, int x, int y, int w, int h, uint flags);
  [DllImport("user32.dll")] public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr context);
  [DllImport("shell32.dll")] public static extern int SHQueryUserNotificationState(out int state);
  public static int NotificationState() { int state; return SHQueryUserNotificationState(out state) >= 0 ? state : -1; }
  public static uint DpiAt(int x, int y) {
    IntPtr probe = CreateWindowExW(0x08000000, "STATIC", "", 0x80000000, x,y,1,1,IntPtr.Zero,IntPtr.Zero,IntPtr.Zero,IntPtr.Zero);
    try { return GetDpiForWindow(probe); } finally { if (probe != IntPtr.Zero) DestroyWindow(probe); }
  }
  public static MonitorRecord[] Monitors() {
    var list = new List<MonitorRecord>();
    MonitorCallback callback = delegate(IntPtr monitor, IntPtr dc, IntPtr rect, IntPtr data) {
      var info = new MonitorInfo(); info.Size = Marshal.SizeOf(typeof(MonitorInfo));
      if (GetMonitorInfoW(monitor, ref info)) list.Add(new MonitorRecord { Device = info.Device, Work = info.Work, Dpi = DpiAt(info.Work.Left+10,info.Work.Top+10) });
      return true;
    };
    EnumDisplayMonitors(IntPtr.Zero,IntPtr.Zero,callback,IntPtr.Zero);
    return list.ToArray();
  }
  [DllImport("user32.dll", CharSet=CharSet.Unicode, EntryPoint="FindWindowW")] public static extern IntPtr Find(string cls, IntPtr title);
  [DllImport("user32.dll", CharSet=CharSet.Unicode, EntryPoint="FindWindowW")] public static extern IntPtr FindTitled(string cls, string title);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern uint RegisterWindowMessageW(string name);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint m, UIntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern IntPtr SendMessageTimeoutW(IntPtr h, uint m, UIntPtr w, IntPtr l, uint flags, uint timeout, out UIntPtr result);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] static extern bool RegisterHotKey(IntPtr h, int id, uint modifiers, uint key);
  [DllImport("user32.dll")] static extern bool UnregisterHotKey(IntPtr h, int id);
  /// Ctrl+Alt+J está livre? Pega e devolve na hora.
  public static bool HotkeyFree() { return RegisterHotKey(IntPtr.Zero, 77, 3, 0x4A) && UnregisterHotKey(IntPtr.Zero, 77); }
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern IntPtr FindWindowExW(IntPtr parent, IntPtr after, string cls, string title);
  [DllImport("user32.dll", CharSet=CharSet.Unicode, EntryPoint="SendMessageW")] static extern IntPtr SendText(IntPtr h, uint m, IntPtr w, string l);
  [DllImport("user32.dll", CharSet=CharSet.Unicode, EntryPoint="SendMessageW")] static extern IntPtr ReadText(IntPtr h, uint m, IntPtr w, System.Text.StringBuilder l);
  static IntPtr NoteEdit() { return FindWindowExW(Find("JorgeTheDuckNote", IntPtr.Zero), IntPtr.Zero, "EDIT", null); }
  public static void SetNote(string text) { SendText(NoteEdit(), 0x0C, IntPtr.Zero, text); }
  public static string GetNote() { var text = new System.Text.StringBuilder(2100); ReadText(NoteEdit(), 0x0D, new IntPtr(2100), text); return text.ToString(); }
  [DllImport("user32.dll")] public static extern uint GetGuiResources(IntPtr process, uint flags);
  [DllImport("user32.dll")] public static extern uint GetDpiForSystem();
  [DllImport("user32.dll")] public static extern int GetSystemMetrics(int index);
}
'@
Add-Type -TypeDefinition (Get-Content "$PSScriptRoot\uia.cs" -Raw -Encoding UTF8)
. "$PSScriptRoot\test-registry.ps1"
function Wait-For([scriptblock]$Condition, [string]$Why) {
    $watch = [Diagnostics.Stopwatch]::StartNew()
    while ($watch.ElapsedMilliseconds -lt 5000) {
        if ($script:process -and $script:process.HasExited) { throw "processo encerrado: $($script:process.ExitCode)" }
        if (& $Condition) { return }
        Start-Sleep -Milliseconds 15
    }
    $bubble = [RuntimeNative]::Find('JorgeTheDuckBubble', [IntPtr]::Zero)
    $names = if ($bubble -ne [IntPtr]::Zero) { (@([Uia]::Find($bubble, 2)) | ForEach-Object { $_.Name }) -join ', ' } else { 'sem balão' }
    throw "$Why; controles: $names; estado de notificação do Windows=$([RuntimeNative]::NotificationState())"
}
function Send-Command([int]$Id) {
    if (-not [RuntimeNative]::PostMessageW($script:duck, 0x111, ([UIntPtr]::new([uint64]$Id)), [IntPtr]::Zero)) { throw "PostMessage falhou: $Id" }
}
function Bubble-Text {
    $h = [RuntimeNative]::Find('JorgeTheDuckBubble', [IntPtr]::Zero)
    if ($h -ne [IntPtr]::Zero -and [RuntimeNative]::IsWindowVisible($h)) { [Uia]::From($h).Name } else { '' }
}
function Invoke-Button([string]$Name) {
    $h = [RuntimeNative]::Find('JorgeTheDuckBubble', [IntPtr]::Zero)
    $button = @([Uia]::Find($h, 2)) | Where-Object { $_.Name -eq $Name } | Select-Object -First 1
    if (-not $button) { throw "botão ausente: $Name; texto: $(Bubble-Text)" }
    $button.Invoke()
}
function Assert-Responsive {
    if ([RuntimeNative]::FindTitled('#32770', 'Jorge the Duck') -ne [IntPtr]::Zero) { throw 'o aplicativo abriu uma caixa de erro' }
    $reply = [UIntPtr]::Zero
    $watch = [Diagnostics.Stopwatch]::StartNew()
    $ok = [RuntimeNative]::SendMessageTimeoutW($script:duck, 0, [UIntPtr]::Zero, [IntPtr]::Zero, 2, 1000, [ref]$reply)
    if ($ok -eq [IntPtr]::Zero) { throw 'interface não respondeu em 1 segundo' }
    $watch.Elapsed.TotalMilliseconds
}
function Read-Trace {
    $stream = [IO.File]::Open($script:tracePath, [IO.FileMode]::Open, [IO.FileAccess]::Read, [IO.FileShare]::ReadWrite)
    $reader = [IO.StreamReader]::new($stream)
    try { @($reader.ReadToEnd() -split "`n" | Where-Object { $_ }) } finally { $reader.Dispose() }
}
function Measure-Scenario([string]$Name, [switch]$Animate) {
    Start-Sleep -Milliseconds 400
    # Pelo tempo do evento, não pela contagem: o log cheio descarta as linhas antigas.
    $traceBefore = if ($Diagnostics -and (Test-Path -LiteralPath $script:tracePath)) { [long]((@(Read-Trace)[-1] -split "`t")[0]) } else { 0 }
    $script:process.Refresh()
    $cpu = $script:process.TotalProcessorTime.TotalMilliseconds
    $watch = [Diagnostics.Stopwatch]::StartNew()
    $latency = @(); $memory = @(); $gdi = @(); $nextTalk = 0
    while ($watch.Elapsed.TotalSeconds -lt $SampleSeconds) {
        if ($Animate -and $watch.ElapsedMilliseconds -ge $nextTalk) { Send-Command 1001; $nextTalk += 750 }
        $latency += Assert-Responsive
        $script:process.Refresh()
        $memory += $script:process.PrivateMemorySize64
        $gdi += [RuntimeNative]::GetGuiResources($script:process.Handle, 0)
        Start-Sleep -Milliseconds 100
    }
    $script:process.Refresh()
    [ordered]@{
        scenario = $Name
        seconds = [math]::Round($watch.Elapsed.TotalSeconds, 3)
        cpuOneCorePercent = [math]::Round(($script:process.TotalProcessorTime.TotalMilliseconds - $cpu) / $watch.Elapsed.TotalMilliseconds * 100, 3)
        privateBytesMax = ($memory | Measure-Object -Maximum).Maximum
        gdiObjectsMin = ($gdi | Measure-Object -Minimum).Minimum
        gdiObjectsMax = ($gdi | Measure-Object -Maximum).Maximum
        responseMillisecondsMax = [math]::Round(($latency | Measure-Object -Maximum).Maximum, 3)
        animationTimerEvents = if ($Diagnostics) { @(Read-Trace | Where-Object { $_ -match "\ttimer\t[124]\t" -and [long](($_ -split "`t")[0]) -gt $traceBefore }).Count } else { $null }
    }
}
$tempRoot = [IO.Path]::GetFullPath([IO.Path]::GetTempPath())
$temporary = Join-Path $tempRoot ('jorge-runtime-' + [guid]::NewGuid().ToString('N'))
$oldAppData = $env:APPDATA
$oldDiagnostics = $env:JORGE_DIAGNOSTICS
$script:process = $null
$script:duck = [IntPtr]::Zero
$measurements = @()
$oldDpiContext = [IntPtr]::Zero
$monitorReport = @()
try {
    if ($CheckMonitors) { $oldDpiContext = [RuntimeNative]::SetThreadDpiAwarenessContext([IntPtr]::new(-4)) }
    New-Item -ItemType Directory -Path (Join-Path $temporary 'JorgeTheDuck') -Force | Out-Null
    $cfg = Join-Path $temporary 'JorgeTheDuck\config.cfg'
    $initialConfig = "visible=true`nbehavior=statue`nsound_enabled=false`n"
    if ($CheckMonitors) { $initialConfig += "monitor=\\.\DISPLAY999`nx=30000`ny=30000`n" }
    [IO.File]::WriteAllText($cfg, $initialConfig)
    $env:APPDATA = $temporary
    $env:JORGE_DIAGNOSTICS = if ($Diagnostics) { '1' } else { $null }
    Enter-TestRegistry $Exe
    $script:process = Start-Process -FilePath $Exe -PassThru -WindowStyle Hidden
    $script:tracePath = Join-Path $temporary "JorgeTheDuck\diagnostics-$($script:process.Id).log"
    Wait-For { $script:duck = [RuntimeNative]::Find('JorgeTheDuckWindow', [IntPtr]::Zero); $script:duck -ne [IntPtr]::Zero } 'janela não apareceu'
    Start-Sleep -Milliseconds 1000
    [RuntimeNative]::PostMessageW($script:duck, [RuntimeNative]::RegisterWindowMessageW('TaskbarCreated'), [UIntPtr]::Zero, [IntPtr]::Zero) | Out-Null
    Start-Sleep -Milliseconds 100
    $null = Assert-Responsive
    if ($CheckMonitors) {
        $screens = @([RuntimeNative]::Monitors())
        if (-not $screens.Count) { throw 'não foi possível enumerar os monitores reais' }
        function On-Screen($screen) {
            $rect = New-Object RuntimeNative+Rect
            [RuntimeNative]::GetWindowRect($script:duck, [ref]$rect) | Out-Null
            $x = ($rect.Left + $rect.Right) / 2; $y = ($rect.Top + $rect.Bottom) / 2
            $x -ge $screen.Work.Left -and $x -lt $screen.Work.Right -and $y -ge $screen.Work.Top -and $y -lt $screen.Work.Bottom
        }
        Wait-For { @($screens | Where-Object { On-Screen $_ }).Count -gt 0 } 'não recuperou a posição do monitor ausente'
        foreach ($screen in $screens) {
            $x = $screen.Work.Left + 100; $y = $screen.Work.Top + 100
            [RuntimeNative]::SetWindowPos($script:duck, [IntPtr]::Zero, $x,$y,0,0,0x15) | Out-Null
            # Safe deferred layout also exercises re-querying actual DPI rather
            # than accepting a pointer owned by the caller of WM_DPICHANGED.
            [RuntimeNative]::PostMessageW($script:duck, 0x2E0, [UIntPtr]::Zero, [IntPtr]::Zero) | Out-Null
            Wait-For {
                $rect = New-Object RuntimeNative+Rect
                [RuntimeNative]::GetWindowRect($script:duck,[ref]$rect) | Out-Null
                $scale = [math]::Max(2,[math]::Round(4 * $screen.Dpi / 96,0,[MidpointRounding]::AwayFromZero))
                (On-Screen $screen) -and ($rect.Right-$rect.Left) -eq (60*$scale) -and ($rect.Bottom-$rect.Top) -eq (52*$scale)
            } "DPI/tamanho incorreto em $($screen.Device)"
            $monitorReport += [ordered]@{ device = $screen.Device; dpi = $screen.Dpi; windowDpi = [RuntimeNative]::GetDpiForWindow($script:duck); workArea = [ordered]@{ left = $screen.Work.Left; top = $screen.Work.Top; right = $screen.Work.Right; bottom = $screen.Work.Bottom } }
        }
        [RuntimeNative]::SetWindowPos($script:duck,[IntPtr]::Zero,30000,30000,0,0,0x15) | Out-Null
        [RuntimeNative]::PostMessageW($script:duck,0x7E,[UIntPtr]::Zero,[IntPtr]::Zero) | Out-Null
        Wait-For { @($screens | Where-Object { On-Screen $_ }).Count -gt 0 } 'mudança de telas deixou o pato fora de um monitor real'
        if ([IO.File]::ReadAllText($cfg) -notmatch 'monitor=\\\\\.\\DISPLAY999') { throw 'fallback apagou a preferência do monitor ausente' }
        Write-Output "PASS monitores: recuperação e DPI em $($screens.Count) telas; preferência ausente preservada"
        if ($CheckMonitorPicker) {
            $target = $screens | Where-Object { -not (On-Screen $_) } | Select-Object -First 1
            if (-not $target) { $target = $screens[0] }
            Send-Command 1020
            Wait-For { [RuntimeNative]::FindForProcess('#32768',[uint32]$script:process.Id) -ne [IntPtr]::Zero } 'seletor de monitor não abriu'
            $menuWindow = [RuntimeNative]::FindForProcess('#32768',[uint32]$script:process.Id)
            $suffix = ' — ' + ($target.Device -replace '^\\\\\.\\','')
            $entry = @([Uia]::Find($menuWindow,4)) | Where-Object { $_.Name -and $_.Name.EndsWith($suffix) } | Select-Object -First 1
            if (-not $entry) { throw "monitor de destino não exposto no seletor: $($target.Device)" }
            $entry.Invoke()
            Wait-For { [IO.File]::ReadAllText($cfg).Contains('monitor='+$target.Device) } 'seleção do monitor não foi persistida'
            Wait-For { On-Screen $target } 'seleção não moveu a janela ao monitor escolhido'
            Write-Output "PASS seletor: $($target.Device) escolhido por UI Automation e persistido"
        }
    }
    if (-not $GeometryOnly -and [RuntimeNative]::NotificationState() -in @(2,3,4)) {
        throw 'Cenários visuais indisponíveis: o Windows sinaliza ocupado/tela cheia/apresentação. Use -CheckMonitors -GeometryOnly para geometria, ou repita os cenários visuais quando a sessão permitir mostrar o Jorge.'
    }
    $effectiveCycles = if ($GeometryOnly) { 0 } else { $Cycles }
    for ($cycle = 1; $cycle -le $effectiveCycles; $cycle++) {
        # Match smoke.ps1: start Debug while a previous talk/hop can still be active.
        Send-Command 1001
        Send-Command 1015
        Wait-For { (Bubble-Text) -match 'explica esse problema' } "ciclo ${cycle}: introdução"
        Invoke-Button 'Começar'
        Wait-For { (Bubble-Text) -match '^1/5:' } "ciclo ${cycle}: pergunta 1"
        Invoke-Button 'Próxima'
        Wait-For { (Bubble-Text) -match '^2/5:' } "ciclo ${cycle}: pergunta 2"
        Invoke-Button 'Pergunta anterior'
        Wait-For { (Bubble-Text) -match '^1/5:' } "ciclo ${cycle}: retorno"
        # A primeira metade cobre exatamente o fluxo intermitente do smoke.
        if ($cycle % 2 -eq 1) {
            Invoke-Button 'Fechar Modo Debug'
        } else {
            for ($question = 2; $question -le 5; $question++) {
                Invoke-Button 'Próxima'
                Wait-For { (Bubble-Text) -match "^$question/5`:" } "ciclo ${cycle}: pergunta $question"
            }
            Invoke-Button 'Concluir'
            Wait-For { (Bubble-Text) -match 'precisava conversar' } "ciclo ${cycle}: conclusão"
            Invoke-Button 'Fechar'
        }
        Wait-For { -not (Bubble-Text) } "ciclo ${cycle}: encerramento"
        if ($cycle % 10 -eq 0) { Write-Output "PASS debug: $cycle/$Cycles ciclos" }
    }
    if ($CheckNotes -and -not $GeometryOnly) {
        # Não aciona "Copiar": isso trocaria a área de transferência de quem testa.
        function Note-Visible { [RuntimeNative]::IsWindowVisible([RuntimeNative]::Find('JorgeTheDuckNote', [IntPtr]::Zero)) }
        function Dialog { [RuntimeNative]::FindTitled('#32770', 'Jorge the Duck') }
        function Answer-Dialog([int]$Id) {
            Wait-For { (Dialog) -ne [IntPtr]::Zero } 'não perguntou antes de descartar as anotações'
            [RuntimeNative]::PostMessageW((Dialog), 0x111, ([UIntPtr]::new([uint64]$Id)), [IntPtr]::Zero) | Out-Null
            Wait-For { (Dialog) -eq [IntPtr]::Zero } 'a pergunta não fechou'
        }
        $foreground = [RuntimeNative]::GetForegroundWindow()
        Send-Command 1015
        Wait-For { (Bubble-Text) -match 'explica esse problema' } 'anotações: introdução'
        if (Note-Visible) { throw 'campo visível fora de uma pergunta' }
        Invoke-Button 'Começar'
        Wait-For { (Bubble-Text) -match '^1/5:' -and (Note-Visible) } 'campo não apareceu na pergunta 1'
        [RuntimeNative]::SetNote("Salvar a ação")
        Invoke-Button 'Próxima'
        Wait-For { (Bubble-Text) -match '^2/5:' -and [RuntimeNative]::GetNote() -eq '' } 'pergunta 2 deveria começar vazia'
        [RuntimeNative]::SetNote("Erro 500")
        Invoke-Button 'Pergunta anterior'
        Wait-For { [RuntimeNative]::GetNote() -eq 'Salvar a ação' } 'a resposta 1 se perdeu ao voltar'
        Send-Command 1005
        Wait-For { -not (Note-Visible) -and -not (Bubble-Text) } 'esconder não tirou o campo'
        Send-Command 1005
        Wait-For { (Bubble-Text) -match '^1/5:' -and (Note-Visible) } 'mostrar não retomou a pergunta'
        if ([RuntimeNative]::GetNote() -ne 'Salvar a ação') { throw 'esconder e mostrar perdeu a resposta' }
        if ([RuntimeNative]::GetForegroundWindow() -ne $foreground) { throw 'o campo tirou o foco sem ser clicado (ou o foco mudou durante o teste)' }
        for ($question = 2; $question -le 5; $question++) { Invoke-Button 'Próxima'; Wait-For { (Bubble-Text) -match "^$question/5`:" } "anotações: pergunta $question" }
        Invoke-Button 'Concluir'
        Wait-For { (Bubble-Text) -match 'precisava conversar' } 'anotações: conclusão'
        if (Note-Visible) { throw 'campo visível na conclusão' }
        if (-not (@([Uia]::Find([RuntimeNative]::Find('JorgeTheDuckBubble', [IntPtr]::Zero), 2)) | Where-Object { $_.Name -eq 'Copiar anotações como Markdown' })) { throw 'botão de copiar ausente' }
        Invoke-Button 'Fechar'
        Answer-Dialog 7
        if (-not ((Bubble-Text) -match 'precisava conversar')) { throw 'responder Não encerrou a sessão' }
        Invoke-Button 'Fechar'
        Answer-Dialog 6
        Wait-For { -not (Bubble-Text) } 'responder Sim não encerrou a sessão'
        if ([RuntimeNative]::GetNote() -ne '') { throw 'a anotação ficou no campo depois de encerrar' }
        if ((Get-ChildItem -LiteralPath $temporary -Recurse -File | Select-String -SimpleMatch 'Erro 500')) { throw 'uma anotação foi parar no disco' }
        Write-Output 'PASS anotações: navegação, esconder, confirmação, foco e nada em disco'

        Send-Command 1015
        Wait-For { (Bubble-Text) -match 'explica esse problema' } 'roteiros: introdução'
        Invoke-Button 'Roteiro: Revisão de código'
        Wait-For { (Bubble-Text) -match 'Me mostra essa mudança' } 'não trocou para revisão de código'
        Invoke-Button 'Roteiro: Decisão técnica'
        Wait-For { (Bubble-Text) -match 'Vamos decidir' } 'não trocou para decisão técnica'
        Invoke-Button 'Começar'
        Wait-For { (Bubble-Text) -match '^1/5: Que problema você precisa resolver' } 'decisão técnica: pergunta 1'
        # Fora da introdução o roteiro não muda.
        Send-Command 1030
        for ($question = 2; $question -le 5; $question++) { Invoke-Button 'Próxima'; Wait-For { (Bubble-Text) -match "^$question/5`:" } "decisão técnica: pergunta $question" }
        if ((Bubble-Text) -notmatch 'Qual você escolhe') { throw 'o roteiro mudou no meio das perguntas' }
        Invoke-Button 'Fechar Modo Debug'
        Wait-For { -not (Bubble-Text) } 'roteiros: encerramento'
        Write-Output 'PASS roteiros: escolha na introdução e perguntas próprias'

        [RuntimeNative]::PostMessageW($script:duck, 0x205, [UIntPtr]::Zero, [IntPtr]::Zero) | Out-Null
        Wait-For { [RuntimeNative]::IsWindowVisible([RuntimeNative]::Find('JorgeTheDuckPanel', [IntPtr]::Zero)) } 'painel não abriu'
        $panel = [RuntimeNative]::Find('JorgeTheDuckPanel', [IntPtr]::Zero)
        function Panel-Item([string]$Name) { @([Uia]::Find($panel, 2)) | Where-Object { $_.Name -eq $Name } | Select-Object -First 1 }
        Wait-For { Panel-Item 'Sair' } 'painel sem controles'
        # WM_PICK: o mesmo caminho do clique, pelo índice do item.
        $names = @([Uia]::Find($panel, 2) | ForEach-Object { $_.Name })
        foreach ($expected in $true, $false) {
            [RuntimeNative]::PostMessageW($panel, 0x8006, ([UIntPtr]::new([uint64][array]::IndexOf($names, 'Som'))), [IntPtr]::Zero) | Out-Null
            Wait-For { (Panel-Item 'Som').Checked -eq $expected } "o painel não mostrou Som=$expected"
        }
        if (-not [RuntimeNative]::IsWindowVisible($panel)) { throw 'o painel fechou ao mudar um ajuste' }
        [RuntimeNative]::PostMessageW($panel, 0x100, [UIntPtr]::new([uint64]0x1B), [IntPtr]::Zero) | Out-Null
        Wait-For { -not [RuntimeNative]::IsWindowVisible($panel) } 'Esc não fechou o painel'
        Write-Output 'PASS painel: continua aberto e atualizado entre ajustes'

        Send-Command 1023
        Wait-For { [IO.File]::ReadAllText($cfg) -match 'godfather=true' } 'Modo Padrinho não foi gravado'
        Send-Command 1001
        Wait-For { Bubble-Text } 'o Padrinho não falou'
        Send-Command 1002
        Wait-For { $text = [IO.File]::ReadAllText($cfg); $text -match 'trash_mode=true' -and $text -match 'godfather=false' } 'o Modo Trash não substituiu o Padrinho'
        Send-Command 1002
        Wait-For { [IO.File]::ReadAllText($cfg) -match 'trash_mode=false' } 'o Modo Trash não desligou'
        Write-Output 'PASS padrinho: gravado, fala e dá lugar ao Modo Trash'

        if (-not [RuntimeNative]::HotkeyFree()) { throw 'Ctrl+Alt+J já está em uso neste PC: não dá para testar o atalho' }
        [RuntimeNative]::PostMessageW($script:duck, 0x312, [UIntPtr]::new([uint64]1), [IntPtr]::Zero) | Out-Null
        Start-Sleep -Milliseconds 300
        if ((Bubble-Text) -match 'explica esse problema') { throw 'o atalho funcionou desligado' }
        Send-Command 1024
        Wait-For { [IO.File]::ReadAllText($cfg) -match 'hotkey=true' } 'o atalho não foi gravado'
        if ([RuntimeNative]::HotkeyFree()) { throw 'o atalho não foi registrado no Windows' }
        # A mensagem que o Windows manda quando a combinação é apertada.
        [RuntimeNative]::PostMessageW($script:duck, 0x312, [UIntPtr]::new([uint64]1), [IntPtr]::Zero) | Out-Null
        Wait-For { (Bubble-Text) -match 'explica esse problema' } 'o atalho não abriu o Modo Debug'
        Send-Command 1018
        Send-Command 1024
        Wait-For { [IO.File]::ReadAllText($cfg) -match 'hotkey=false' } 'o atalho não desligou'
        Wait-For { [RuntimeNative]::HotkeyFree() } 'a combinação não foi devolvida'
        Write-Output 'PASS atalho: desligado por padrão, registra, abre o Debug e devolve a combinação'

        $before = [IO.File]::ReadAllText($cfg)
        Send-Command 1025
        Wait-For { [RuntimeNative]::FindForProcess('#32768',[uint32]$script:process.Id) -ne [IntPtr]::Zero } 'as durações da pausa não abriram'
        $choices = @([Uia]::Find([RuntimeNative]::FindForProcess('#32768',[uint32]$script:process.Id),4))
        ($choices | Where-Object { $_.Name -eq 'Por 30 minutos' } | Select-Object -First 1).Invoke()
        function Open-Panel {
            [RuntimeNative]::PostMessageW($script:duck, 0x205, [UIntPtr]::Zero, [IntPtr]::Zero) | Out-Null
            Wait-For { [RuntimeNative]::IsWindowVisible([RuntimeNative]::Find('JorgeTheDuckPanel', [IntPtr]::Zero)) } 'painel não abriu'
            $script:panel = [RuntimeNative]::Find('JorgeTheDuckPanel', [IntPtr]::Zero)
        }
        function Panel-Has([string]$Name) { [bool](@([Uia]::Find($script:panel, 2)) | Where-Object { $_.Name -eq $Name }) }
        Start-Sleep -Milliseconds 200
        Open-Panel
        Wait-For { Panel-Has 'Encerrar pausa' } 'o painel não mostra a pausa'
        # Encerrar atualiza o painel aberto.
        Send-Command 1029
        Wait-For { Panel-Has 'Pausar' } 'a pausa não encerrou'
        [RuntimeNative]::PostMessageW($script:panel, 0x100, [UIntPtr]::new([uint64]0x1B), [IntPtr]::Zero) | Out-Null
        Send-Command 1028
        Send-Command 1001
        Wait-For { Bubble-Text } 'pausado, ele deveria responder quando chamado'
        Send-Command 1029
        if ([IO.File]::ReadAllText($cfg) -ne $before) { throw 'a pausa não deveria ser gravada' }
        Write-Output 'PASS pausa: duração, painel, resposta ao chamado e nada gravado'
    }
    if (-not $GeometryOnly) {
    # A última fala pode ficar na tela mais que os 5 s do Wait-For.
    $quiet = [Diagnostics.Stopwatch]::StartNew()
    while ((Bubble-Text) -and $quiet.Elapsed.TotalSeconds -lt 12) { Start-Sleep -Milliseconds 100 }
    if (Bubble-Text) { throw 'a última fala não terminou' }
    Start-Sleep -Milliseconds 2500
    $measurements += Measure-Scenario 'idle-statue'
    Send-Command 1001
    Wait-For { Bubble-Text } 'fala não apareceu'
    $measurements += Measure-Scenario 'bubble-and-hops' -Animate
    Send-Command 1005
    Wait-For { -not [RuntimeNative]::IsWindowVisible($script:duck) } 'não escondeu'
    $measurements += Measure-Scenario 'hidden'
    Send-Command 1005
    Wait-For { [RuntimeNative]::IsWindowVisible($script:duck) } 'não mostrou'
    Send-Command 1014
    $measurements += Measure-Scenario 'explorer'
    Send-Command 1028
    $measurements += Measure-Scenario 'paused'
    if ($Diagnostics -and $measurements[-1].animationTimerEvents -ne 0) { throw 'pausado, continuou processando timers de animação' }
    Send-Command 1029
    if ($Diagnostics -and ($measurements | Where-Object { $_.scenario -eq 'hidden' }).animationTimerEvents -ne 0) { throw 'aplicativo oculto continuou processando timers de animação' }
    }
    if ($CheckPersistence) {
        # A reader denying deletion used to block the UI during rename retries.
        # Release before retries expire, so no error dialog needs user input.
        $guard = [IO.File]::Open($cfg, [IO.FileMode]::Open, [IO.FileAccess]::Read, [IO.FileShare]::Read)
        $blockedResponses = @()
        try {
            Send-Command 1004
            Start-Sleep -Milliseconds 25
            for ($probe = 0; $probe -lt 5; $probe++) {
                $blockedResponses += Assert-Responsive
                Start-Sleep -Milliseconds 15
            }
        } finally { $guard.Dispose() }
        $maxBlocked = ($blockedResponses | Measure-Object -Maximum).Maximum
        if ($maxBlocked -ge 100) { throw "gravação bloqueou a interface por $maxBlocked ms" }
        Wait-For { ([IO.File]::ReadAllText($cfg)) -match 'sound_enabled=true' } 'preferência não persistiu após liberar o arquivo'
        Write-Output "PASS persistência: interface respondeu em até $([math]::Round($maxBlocked, 3)) ms com arquivo bloqueado"
        # Odd number of queued toggles followed immediately by Quit. The saved
        # result after exit must include every accepted change, in order.
        for ($change = 0; $change -lt 11; $change++) { Send-Command 1004 }
        Send-Command 1008
        if (-not $script:process.WaitForExit(5000)) { throw 'não drenou a fila antes de sair' }
        if ([IO.File]::ReadAllText($cfg) -notmatch 'sound_enabled=false') { throw 'alterações rápidas foram perdidas ao sair' }
        Write-Output 'PASS persistência: 11 alterações rápidas confirmadas antes da saída'
    }
    $environmentInfo = [ordered]@{
        os = [Environment]::OSVersion.VersionString
        processor = [Environment]::GetEnvironmentVariable('PROCESSOR_IDENTIFIER')
        logicalProcessors = [Environment]::ProcessorCount
        systemDpi = [RuntimeNative]::GetDpiForSystem()
        monitorCount = [RuntimeNative]::GetSystemMetrics(80)
        notificationState = [RuntimeNative]::NotificationState()
        rustc = ((& rustc -Vv) -join "`n")
        executable = $Exe
        executableSha256 = (Get-FileHash -LiteralPath $Exe -Algorithm SHA256).Hash
    }
    $renderSummary = $null
    if ($Diagnostics) {
        $renders = @(Read-Trace | Where-Object { $_ -match "\trender_us\t" } | ForEach-Object { [long]($_ -split "`t")[2] } | Sort-Object)
        if ($renders.Count -gt 0) {
            $renderSummary = [ordered]@{ samples = $renders.Count; p95Microseconds = $renders[[math]::Ceiling($renders.Count * 0.95) - 1]; maxMicroseconds = $renders[-1] }
        }
        Read-Trace | Set-Content -LiteralPath ([IO.Path]::ChangeExtension($OutputPath, '.log')) -Encoding UTF8
    }
    $report = [ordered]@{ capturedAt = (Get-Date -Format o); environment = $environmentInfo; debugCycles = $effectiveCycles; geometryOnly = [bool]$GeometryOnly; monitorPickerChecked = [bool]$CheckMonitorPicker; persistenceChecked = [bool]$CheckPersistence; diagnosticsEnabled = [bool]$Diagnostics; monitors = $monitorReport; render = $renderSummary; measurements = $measurements }
    $report | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath $OutputPath -Encoding UTF8
    Write-Output ($measurements | ConvertTo-Json)
    Write-Output "PASS relatório: $OutputPath"
} finally {
    if ($script:process -and -not $script:process.HasExited) {
        try { Send-Command 1008 } catch { Write-Warning "Não foi possível pedir a saída do processo de teste: $_" }
        if (-not $script:process.WaitForExit(5000)) { Stop-Process -Id $script:process.Id -Force }
    }
    if ($script:process) { $script:process.Dispose() }
    if ($Diagnostics -and $script:tracePath -and (Test-Path -LiteralPath $script:tracePath)) {
        try { Read-Trace | Set-Content -LiteralPath ([IO.Path]::ChangeExtension($OutputPath, '.log')) -Encoding UTF8 }
        catch { Write-Warning "Não foi possível preservar o diagnóstico: $_" }
    }
    $env:APPDATA = $oldAppData
    $env:JORGE_DIAGNOSTICS = $oldDiagnostics
    if ($oldDpiContext -ne [IntPtr]::Zero) { [RuntimeNative]::SetThreadDpiAwarenessContext($oldDpiContext) | Out-Null }
    $registryUntouched = Exit-TestRegistry
    $resolvedTemporary = [IO.Path]::GetFullPath($temporary)
    if (-not $resolvedTemporary.StartsWith($tempRoot, [StringComparison]::OrdinalIgnoreCase) -or (Split-Path $resolvedTemporary -Leaf) -notmatch '^jorge-runtime-[0-9a-f]{32}$') { throw 'diretório de limpeza inválido' }
    if (Test-Path -LiteralPath $resolvedTemporary) { Remove-Item -LiteralPath $resolvedTemporary -Recurse -Force }
    if (-not $registryUntouched) { throw 'a entrada real de inicialização foi alterada' }
}
