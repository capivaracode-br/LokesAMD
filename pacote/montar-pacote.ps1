# Monta a pasta pronta para jogar a partir desta arvore de codigo (larp v1.2.4-amd, branch nosso-amd):
#   bin\Lokes.exe (o target\release\larp.exe) e bin\shader-replace\ da compilacao (target\release, target\shader-replace),
#   as DLLs (SDL3, runtime do VC++, D3D12, FSR, DLSS) de um pacote larp que ja funciona,
#   o launcher (lokes-app\target\release\Lokes.exe) e os scripts e o options.ini desta pasta (pacote\).
#
# Antes, na raiz do codigo:  cargo build --release -p larp
# Depois:
#   powershell -ExecutionPolicy Bypass -File pacote\montar-pacote.ps1 -Base "C:\caminho\larp-amd-otimizado-v29" -Saida "C:\caminho\Larp-AMD"
#
# -Base: um pacote larp completo (o bin\ dele tem SDL3.dll, D3D12\, fsr\, dlss\). Nada dele e alterado.
# -Saida: pasta nova; se ja existir, so bin\ e os scripts sao substituidos (cache\, data\ e game-dir.txt ficam).
param(
    [Parameter(Mandatory)][string]$Base,
    [Parameter(Mandatory)][string]$Saida
)
$ErrorActionPreference = 'Stop'
$pacote = $PSScriptRoot
$raiz = Split-Path -Parent $pacote

$exe = Join-Path $raiz 'target\release\larp.exe'
$shaders = Join-Path $raiz 'target\shader-replace'
if (-not (Test-Path $exe)) { throw "sem ${exe}: rode antes  cargo build --release -p larp" }
if (-not (Test-Path $shaders)) { throw "sem ${shaders}: a compilacao nao gerou os shaders de substituicao" }
if ((Get-Item $exe).LastWriteTime -lt (Get-Item $shaders).LastWriteTime.AddHours(-12)) {
    Write-Host 'aviso: larp.exe e shader-replace\ parecem de compilacoes diferentes'
}

$baseBin = Join-Path $Base 'bin'
foreach ($item in 'msvcp140.dll', 'vcruntime140.dll', 'vcruntime140_1.dll', 'D3D12', 'fsr', 'dlss') {
    if (-not (Test-Path (Join-Path $baseBin $item))) { throw "sem $item em $baseBin" }
}

# A saida nao pode ficar dentro do codigo: o larp se recusa a gravar cache e logs abaixo de .larp-root.
$saidaCheia = [IO.Path]::GetFullPath($Saida)
if ($saidaCheia.StartsWith([IO.Path]::GetFullPath($raiz), [StringComparison]::OrdinalIgnoreCase)) {
    throw "a saida $saidaCheia fica dentro do codigo ($raiz): escolha uma pasta fora dele"
}

$bin = Join-Path $saidaCheia 'bin'
if (Test-Path $bin) { Remove-Item -Recurse -Force $bin }
New-Item -ItemType Directory -Force $bin | Out-Null

Copy-Item $exe (Join-Path $bin 'Lokes.exe')
Copy-Item -Recurse $shaders (Join-Path $bin 'shader-replace')
foreach ($item in 'msvcp140.dll', 'vcruntime140.dll', 'vcruntime140_1.dll', 'D3D12', 'fsr', 'dlss') {
    Copy-Item -Recurse (Join-Path $baseBin $item) $bin
}
# SDL3.dll e opcional (controles DualShock/DualSense por SDL); vem junto se o pacote base tiver.
if (Test-Path (Join-Path $baseBin 'SDL3.dll')) { Copy-Item (Join-Path $baseBin 'SDL3.dll') $bin }
Copy-Item (Join-Path $pacote 'bin\launch.ps1'), (Join-Path $pacote 'bin\configure.ps1'), (Join-Path $pacote 'bin\update-from-old-folder.ps1') $bin
foreach ($f in 'configure.cmd', 'series-x.cmd', 'series-s.cmd', 'benchmark.cmd', 'update-from-old-folder.cmd', 'controls.example.ini', '2b-Optional-Defender-Exclusion-RunAsAdmin.bat', 'LEIA-ME.txt', 'CREDITOS.txt') {
    Copy-Item (Join-Path $pacote $f) $saidaCheia
}
# O launcher (cd lokes-app; cargo build --release), ao lado dos scripts, e a licenca da letra dele.
$launcher = Join-Path $raiz 'lokes-app\target\release\Lokes.exe'
if (Test-Path $launcher) {
    Copy-Item $launcher (Join-Path $saidaCheia 'Lokes.exe') -Force
    Copy-Item (Join-Path $raiz 'lokes-app\assets\Kanit-OFL.txt') $bin
} else { Write-Host "aviso: sem ${launcher}: o pacote sai sem o launcher" }
# options.ini: o de uma montagem anterior fica (sao os ajustes de quem joga); senao, o desta pasta.
$ini = Join-Path $saidaCheia 'options.ini'
if (-not (Test-Path $ini)) { Copy-Item (Join-Path $pacote 'options.ini') $ini }
else { Write-Host "options.ini ja existia em $saidaCheia e foi mantido; o novo esta em pacote\options.ini" }

$hash = (Get-FileHash $exe).Hash.Substring(0, 12).ToLowerInvariant()
# (So o nome das pastas: o caminho inteiro diria o nome do usuario do Windows a quem baixar o pacote.)
"bin\Lokes.exe: Lokes (port do larp v1.2.4-amd, codigo em $(Split-Path -Leaf $raiz)), compilado $((Get-Item $exe).LastWriteTime.ToString('yyyy-MM-dd HH:mm')), sha256 $hash...
DLLs de: $(Split-Path -Leaf $Base)
Montado em $(Get-Date -Format 'yyyy-MM-dd HH:mm') por pacote\montar-pacote.ps1" | Set-Content -Encoding utf8 (Join-Path $saidaCheia 'BUILD.txt')

Write-Host "pronto: $saidaCheia"
Write-Host 'agora: abra o Lokes.exe (ou configure.cmd, uma vez, e series-s.cmd)'
