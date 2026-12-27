# Lokes: starts the game with bin\Lokes.exe (larp.exe in older packages; Lokes, port baseado no larp v1.2.4-amd; creditos em CREDITOS.txt), in its window, and waits for it to end. Started
# by series-x.cmd (the game sees an Xbox Series X) and series-s.cmd (which passes -SeriesS); both hand
# on -Intro, which keeps the game's intro video.
#
# The game's folder is read from game-dir.txt (configure.cmd writes it), the options from options.ini,
# both in the package's folder, at each launch. The shader cache, the game's saves and settings, and the
# log stay there too: cache\, data\, logs\play.log (written anew at each launch).
#
# Perfil AMD: Ryzen 5000 (Zen 3) em diante e Radeon RX 6000 (RDNA 2) em diante. dstorage_workers = auto
# e stream_budget = auto se ajustam ao processador e a placa.
param([switch]$Intro, [switch]$SeriesS, [string]$Bench = '', [string]$Exe = '')
$ErrorActionPreference = 'Stop'
$bin = $PSScriptRoot
$here = Split-Path -Parent $bin

$gameFile = Join-Path $here 'game-dir.txt'
if (-not (Test-Path $gameFile)) { throw 'no game-dir.txt: run configure.cmd first' }
# (UTF8: o Lokes.exe grava sem BOM, e sem isto uma pasta com acento nao seria achada.)
$gameDir = (Get-Content $gameFile -TotalCount 1 -Encoding UTF8).Trim()
$title = Join-Path $gameDir 'game_scarlett_master.exe'
if (-not (Test-Path $title)) { throw "no game at ${title}: run configure.cmd again" }
if (-not $Exe) { $Exe = if (Test-Path (Join-Path $bin 'Lokes.exe')) { 'Lokes.exe' } else { 'larp.exe' } }
$exe = Join-Path $bin $Exe
if (-not (Test-Path $exe)) { throw "no $exe" }

# options.ini: `key = value` lines, `;` starts a comment. A key left out keeps the value below.
$ini = Join-Path $here 'options.ini'
$opt = @{
    frame_rate = '60'; stream_budget = 'auto'; kept_mips_mb = 'auto'; resolution = 'default'
    wave_lanes = 'default'; antilag2 = 'off'; gpu_debug = 'off'; dstorage_workers = 'auto'
    dstorage_staging_mb = 'default'; pipeline_workers = 'default'; async_compute = 'off'
    fsr_fg_version = 'default'; audio_gain = 'default'; audio_convolve = 'on'
    upscaler_mode = 'auto'; frame_generation = 'auto'; frame_generator = 'auto'; texture_detail = 'auto'; fsr_versao = 'auto'
    coherent_views = 'off'; alias_reuse = 'on'; stream_loan = 'on'; perfil_grafico = 'auto'; audio_thread = 'on'; frame_generation_min = 'off'; nitidez = 'on'; nitidez_vetores = 'normal'; ritmo = 'on'; vrs = 'off'; turbo = 'off'; resolucao_dinamica = 'off'; raio_x = 'off'; chuva = 'off'; anisotropia = 'jogo'
    trainer = 'on'; diagnostico = 'off'; log_memoria = 'off'
}
$padrao = $opt.Clone()
if (Test-Path $ini) {
    foreach ($line in Get-Content $ini) {
        $t = ($line -replace '[;#].*$', '').Trim()
        if (-not $t) { continue }
        $k, $v = $t -split '=', 2 | ForEach-Object { $_.Trim().ToLowerInvariant() }
        if ($null -eq $v -or -not $opt.ContainsKey($k)) { throw "${ini}: not an option: $line" }
        $opt[$k] = $v
    }
}

# O que esta partida pediu, sem o que ja e padrao: vai para o lado do log dela (logs\play.opcoes), e o Lokes.exe
# guarda com o fps que deu.
$pedido = @("serie=$(if ($SeriesS) { 'S' } else { 'X' })") + @($opt.Keys | Sort-Object | Where-Object { $opt[$_] -ne $padrao[$_] } | ForEach-Object { "$_=$($opt[$_])" })

function Check($key, $pattern, $what) {
    if ($opt[$key] -notmatch "^($pattern)$") { throw "${ini}: $key is $what, not $($opt[$key])" }
}
Check 'frame_rate' '30|40|60' '30, 40 or 60'
Check 'stream_budget' 'default|auto|[1-9][0-9]{0,6}' 'default, auto or a number of MB (as 2000)'
Check 'wave_lanes' 'default|32|64' 'default, 32 or 64'
Check 'kept_mips_mb' 'default|auto|[1-9][0-9]{1,4}' 'default, auto or a number of MB (as 512)'
Check 'resolution' 'default|4k|2160p|1440p|1080p|936p|720p|[1-9][0-9]{2,4}x[1-9][0-9]{2,4}' 'default, 1080p, 1440p, 4k, 936p, 720p or WxH'
Check 'antilag2' 'off|on' 'off or on'
Check 'fsr_fg_version' 'default|3\.1|4\.0|[34]\.[0-9]+\.[0-9]+' 'default, 3.1, 4.0 or a version as 3.1.6'
Check 'audio_gain' 'default|[0-4](\.[0-9]+)?' 'default or a number from 0 to 4 (as 0.7)'
Check 'audio_convolve' 'off|on' 'off or on'
Check 'upscaler_mode' 'auto|menu|native|ultra_quality|quality|balanced|performance|ultra_performance' 'auto, menu, native, ultra_quality, quality, balanced, performance or ultra_performance'
Check 'fsr_versao' 'auto|3\.1' 'auto or 3.1'
Check 'frame_generation' 'auto|menu|off|2x|3x|4x|5x|6x' 'auto, menu, off, 2x, 3x, 4x, 5x or 6x'
Check 'frame_generator' 'auto|fsr|mvfg' 'auto, fsr or mvfg'
Check 'texture_detail' 'auto|menu|full|1|2' 'auto, menu, full, 1 or 2 (levels down)'
Check 'coherent_views' 'off|on|default' 'off, on or default'
Check 'alias_reuse' 'off|on' 'off or on'
Check 'stream_loan' 'off|on' 'off or on'
Check 'audio_thread' 'off|on' 'off or on'
Check 'nitidez' 'off|on|debug|0?\.\d+|1' 'off, on, debug or a strength from 0.1 to 1'
Check 'ritmo' 'off|on' 'off or on'
Check 'nitidez_vetores' 'normal|invertido' 'normal or invertido'
Check 'vrs' 'off|on|forte' 'off, on or forte'
Check 'turbo' 'off|on|\d{2}' 'off, on or a frame rate (15 to 99)'
Check 'resolucao_dinamica' 'off|\d{2}' 'off or a frame rate (15 to 60)'
Check 'raio_x' 'off|on' 'off or on'
Check 'chuva' 'off|on' 'off or on'
Check 'anisotropia' 'jogo|8|16' 'jogo, 8 or 16'
Check 'frame_generation_min' 'off|\d{1,2}' 'off or a frame rate (10 to 60)'
Check 'perfil_grafico' 'auto|leve|console|menu' 'auto, leve, console or menu'
Check 'trainer' 'off|on' 'off or on'
Check 'gpu_debug' 'off|on' 'off or on'
Check 'dstorage_workers' 'default|auto|[1-9][0-9]?' 'default, auto or a number from 1 to 64'
Check 'dstorage_staging_mb' 'default|[1-9][0-9]{1,2}' 'default or a number from 16 to 512'
Check 'pipeline_workers' 'default|low|medium|high|max|[1-9][0-9]?' 'default, low, medium, high, max or a number'
Check 'async_compute' 'off|on|6' 'off, on or 6'
Check 'diagnostico' 'off|on' 'off or on'
Check 'log_memoria' 'off|on' 'off or on'

# dstorage_workers = auto: uma thread por nucleo fisico (Ryzen 5 5600 = 6, 5800X3D/7800X3D = 8,
# 5950X = 16), em vez de uma por thread logica, que disputam os nucleos com as threads do jogo.
if ($opt['dstorage_workers'] -eq 'auto') {
    $cores = 0
    try { $cores = [int](Get-CimInstance Win32_Processor | Measure-Object -Property NumberOfCores -Sum).Sum } catch { }
    if ($cores -lt 4) { $cores = [Math]::Max(4, [int]([Environment]::ProcessorCount / 2)) }
    $opt['dstorage_workers'] = [string]$cores
}

# stream_budget = auto: pela VRAM da maior placa de video (a iGPU dos Ryzen 7000 fica de fora por ser
# menor). 6 GB = 2300; 8 GB (RX 6600, 7600) = 2500; 10-12 GB (6700 XT, 7700 XT) = 3000. 16 GB ou mais = o do jogo. 2000 (o
# valor antigo para 8 GB) deixou o carregamento parado no prologo numa RX 7600.
$vramGB = 0
if ($true) {
    $class = 'HKLM:\SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}'
    try {
        foreach ($key in Get-ChildItem $class -ErrorAction SilentlyContinue | Where-Object { $_.PSChildName -match '^\d{4}$' }) {
            $bytes = (Get-ItemProperty $key.PSPath -Name 'HardwareInformation.qwMemorySize' -ErrorAction SilentlyContinue).'HardwareInformation.qwMemorySize'
            if ($bytes -is [array]) { $bytes = [BitConverter]::ToUInt64([byte[]]$bytes, 0) }
            if ($bytes) { $vramGB = [Math]::Max($vramGB, [Math]::Round([double]$bytes / 1GB)) }
        }
    } catch { }
    if ($opt['stream_budget'] -eq 'auto') {
        # Clancy 1.8.4/1.8.5 mediu: 2500 numa placa de 8 GB recusou dezenas de milhoes de texturas em
        # 5 min (texturas borradas, p99 de 47-54 ms) contra quase nenhuma com 2800-3000 (p99 29-33 ms).
        # Na RX 7600 (Lokes, 14/12) 3000 deixou a placa 400-500 MB acima do orcamento em 6 min, e o
        # Windows tirou da VRAM o que o GI do jogo usa: o shader 39f0e9aeb156a61c foi de 0,4 para 22 ms
        # por quadro (de 20 para 12 FPS). 2500 em placas de 8 GB na AMD; 3000 so em 10-12 GB.
        $opt['stream_budget'] = if ($vramGB -gt 0 -and $vramGB -lt 7) { '2300' }
            elseif ($vramGB -gt 0 -and $vramGB -lt 10) { '2500' }
            elseif ($vramGB -gt 0 -and $vramGB -lt 16) { '3000' } else { 'default' }
    }
    if ($vramGB -gt 0 -and $vramGB -lt 8) {
        Write-Host "aviso: placa com $vramGB GB de VRAM, abaixo do minimo testado (8 GB); prefira series-s.cmd"
    }
}
# kept_mips_mb = auto: teto do cache de niveis de mip guardados (LARP_KEPT_MIPS_MB). Sem teto ele cresce
# ate o limite em placas de 8 a 12 GB (issue #889 do larp); a documentacao sugere 512 nelas.
# 16 GB ou mais (ou VRAM nao lida): sem teto, como o padrao.
# upscaler_mode, frame_generation e texture_detail = auto: o que cabe na VRAM. Abaixo de 10 GB (RX 6600,
# 7600): render na metade do tamanho (performance), sem geracao de quadros, texturas 1 nivel abaixo; numa
# RX 7600 em ultra qualidade com 2x o jogo usou 8,6 GB num orcamento de 6,9 e caiu para 4 fps.
# De 10 a 15 GB: qualidade, o resto no menu. 16 GB ou mais: tudo no menu (F10). menu: nada fixado.
$small = $vramGB -gt 0 -and $vramGB -lt 10
$mid = $vramGB -ge 10 -and $vramGB -lt 16
if ($opt['upscaler_mode'] -eq 'auto') { $opt['upscaler_mode'] = if ($small) { 'performance' } elseif ($mid) { 'quality' } else { 'menu' } }
if ($opt['frame_generation'] -eq 'auto') { $opt['frame_generation'] = if ($small) { 'off' } else { 'menu' } }
if ($opt['texture_detail'] -eq 'auto') { $opt['texture_detail'] = if ($small) { '1' } else { 'menu' } }
if ($opt['perfil_grafico'] -eq 'auto') { $opt['perfil_grafico'] = if ($small) { 'leve' } else { 'menu' } }
if ($opt['kept_mips_mb'] -eq 'auto') {
    $opt['kept_mips_mb'] = if ($vramGB -gt 0 -and $vramGB -lt 16) { '512' } else { 'default' }
}

# Only these switches: none taken over from the shell this is started in.
Get-ChildItem env:LARP_* | ForEach-Object { Remove-Item "env:$($_.Name)" }
$env:LARP_CACHE_DIR = Join-Path $here 'cache'
# cache-dir.txt: os shaders noutro disco (Lokes.exe, Ajuda > Pasta dos shaders).
$cacheFile = Join-Path $here 'cache-dir.txt'
if (Test-Path $cacheFile) {
    $cacheDir = "$(Get-Content $cacheFile -TotalCount 1 -Encoding UTF8)".Trim()
    if ($cacheDir) {
        # Sem o disco, comecar do zero noutro lugar levaria uma hora: melhor parar e dizer.
        if (-not (Test-Path -LiteralPath $cacheDir)) { throw "a pasta dos shaders nao esta la: $cacheDir (o disco esta ligado?)" }
        $env:LARP_CACHE_DIR = $cacheDir
    }
}
$env:LARP_DATA_DIR = Join-Path $here 'data'
$env:LARP_FRAME_RATE = $opt['frame_rate']
$env:LARP_DLSS_PATH = Join-Path $bin 'dlss'
$env:LARP_FSR_PATH = Join-Path $bin 'fsr'
if ($opt['wave_lanes'] -ne 'default') { $env:LARP_HOST_MAX_WAVE = $opt['wave_lanes'] }
if ($opt['kept_mips_mb'] -ne 'default') { $env:LARP_KEPT_MIPS_MB = $opt['kept_mips_mb'] }
if ($opt['resolution'] -ne 'default') { $env:LARP_RESOLUTION = $opt['resolution'] }
if ($opt['antilag2'] -eq 'on') { $env:LARP_ANTILAG2 = '1' }
$scale = @{ native = '1'; ultra_quality = '0.77'; quality = '0.6667'; balanced = '0.58'; performance = '0.5'; ultra_performance = '0.3334' }
if ($opt['upscaler_mode'] -ne 'menu') { $env:LARP_UPSCALER_SCALE = $scale[$opt['upscaler_mode']] }
# fsr_versao: auto deixa o runtime da AMD escolher (FSR 4 em RX 7000/9000, 3.1 nas outras); 3.1 forca o antigo, sem
# rede neural. O log diz qual rodou: runs="...".
if ($opt['fsr_versao'] -ne 'auto') { $env:LARP_FSR_VERSION = $opt['fsr_versao'] }
if ($opt['frame_generation'] -ne 'menu') { $env:LARP_FRAME_GENERATION = $opt['frame_generation'] }
# frame_generator: o FSR da AMD gera 1 quadro (2x); 3x a 6x so o MVFG, o gerador do proprio larp (roda em qualquer
# placa, sem runtime da AMD nem da NVIDIA). auto: FSR em 2x, MVFG acima.
$gen = $opt['frame_generator']
if ($gen -eq 'auto' -and $opt['frame_generation'] -match '^[3-6]x$') { $gen = 'mvfg' }
if ($gen -ne 'auto') { $env:LARP_FRAME_GENERATOR = $gen }
if ($opt['texture_detail'] -ne 'menu') { $env:LARP_TEXTURE_DETAIL = if ($opt['texture_detail'] -eq 'full') { '0' } else { $opt['texture_detail'] } }
# coherent_views: off (o padrao deste pacote) traduz sem as views coerentes que a v1.2.4 liga em AMD;
# com elas o compilador da AMD leva muito mais em cada pipeline (Clancy mediu ~150 por minuto numa RX 7800 XT
# contra o conjunto inteiro em ~5 min). on: corrige bocas de NPC deformadas em RDNA (#1119). Muda o cache.
if ($opt['coherent_views'] -eq 'off') { $env:LARP_COHERENT_VIEWS = '0' }
elseif ($opt['coherent_views'] -eq 'on') { $env:LARP_COHERENT_VIEWS = '1' }
if ($opt['alias_reuse'] -eq 'off') { $env:LARP_ALIAS_REUSE = '0' }
if ($opt['stream_loan'] -eq 'off') { $env:LARP_STREAM_LOAN = '0' }
if ($opt['audio_thread'] -eq 'on') { $env:LARP_AUDIO_DECODE_THREAD = '1' }
# Nitidez (Lokes): anti-ghosting sobre os quadros que o FSR gera. on = forca 0.7; debug = on e pinta de vermelho o que corrigiu.
switch ($opt['nitidez']) {
    'off' { }
    'on' { $env:LARP_NITIDEZ = 'on' }
    'debug' { $env:LARP_NITIDEZ = 'on'; $env:LARP_NITIDEZ_DEBUG = '1' }
    default { $env:LARP_NITIDEZ = $opt['nitidez'] }
}
# ritmo: os quadros do MVFG espalhados por igual a partir de quando ficam prontos (crate::spread).
if ($opt['ritmo'] -eq 'off') { $env:LARP_FG_SPREAD = '0' }
if ($opt['nitidez_vetores'] -eq 'invertido') { $env:LARP_MVFG_OFF = 'mvflip' }
# Tecnologias do Lokes: VRS (sombreamento variavel), resolucao dinamica, Raio-X (tempo de cada etapa na placa).
if ($opt['vrs'] -ne 'off') { $env:LARP_VRS = $opt['vrs'] }
if ($opt['anisotropia'] -ne 'jogo') { $env:LARP_ANISO = $opt['anisotropia'] }
if ($opt['turbo'] -ne 'off') { $env:LARP_LOKES_TURBO = $opt['turbo'] }
if ($opt['resolucao_dinamica'] -ne 'off') { $env:LARP_DRS = $opt['resolucao_dinamica'] }
if ($opt['raio_x'] -eq 'on') { $env:LARP_CARD_TIMES = '1' }
# Chuva (VODKA / Enlil / KetcappDev): devolve a chuva caindo no mundo aberto; missoes e cutscenes ficam com a delas.
if ($opt['chuva'] -eq 'on') { $env:LARP_RAIN_FIX = '1' }
if ($opt['frame_generation_min'] -ne 'off') { $env:LARP_FG_AUTO_MIN = $opt['frame_generation_min'] }
if ($opt['fsr_fg_version'] -ne 'default') { $env:LARP_FSR_FG_VERSION = $opt['fsr_fg_version'] }
if ($opt['audio_gain'] -ne 'default') { $env:LARP_DSP_GAIN = $opt['audio_gain'] }
if ($opt['audio_convolve'] -eq 'off') { $env:LARP_DSP_CONVOLVE = '0' }
# Como no launch.ps1 do pacote v1.1.11: gatilhos do DualSense, icones de botao pelo controle em uso.
$env:LARP_DS_TRIGGERS = '1'
$env:LARP_PROMPTS = 'auto'
if ($opt['trainer'] -eq 'on') { $env:LARP_TRAINER = '1' }
if ($opt['gpu_debug'] -eq 'on') { $env:LARP_D3D12_DRED = '1' }
if ($opt['dstorage_workers'] -ne 'default') { $env:LARP_DSTORAGE_WORKERS = $opt['dstorage_workers'] }
if ($opt['dstorage_staging_mb'] -ne 'default') { $env:LARP_DSTORAGE_STAGING_MB = $opt['dstorage_staging_mb'] }
if ($opt['pipeline_workers'] -ne 'default') { $env:LARP_PRELOAD_THREADS = $opt['pipeline_workers'] }
# Async compute do jogo: com as 5 threads de gravacao do proprio jogo o larp nao desliga o async compute.
if ($opt['async_compute'] -eq 'on') { $env:LARP_SUBRENDER_WORKERS = '5' }
# 6: seis threads de gravacao, sem async compute. O VODKA (skuza, GPL-3) mediu num Ryzen 5 7600 (6C/12T):
# +4,4% de FPS em cena pesada e p99 14% menor contra as 8 que o larp poe sozinho com async_compute = off.
if ($opt['async_compute'] -eq '6') { $env:LARP_SUBRENDER_WORKERS = '6' }
if ($opt['diagnostico'] -eq 'on') { $env:LARP_CARD_TIMES = '1'; $env:LARP_STALL_S = '1' }
# log_memoria: as linhas de debug da memoria da placa (a cada 30 s e quando o uso passa do orcamento):
# o que cada pool ocupa, o espaco livre dos heaps, o pool de alias e os mips guardados.
if ($opt['log_memoria'] -eq 'on') {
    $env:LARP_LOG = 'info,larp_gpu::hostmem=debug,larp_gpu::cardmem=debug,larp_gpu::poolheap=debug,larp_gpu::texheap=debug,larp_gpu::mips=debug'
}

# perfil_grafico = leve: opcoes graficas do proprio jogo (as da pagina "Nao testadas" do F10) que mais
# pesam numa placa de 8 GB, gravadas no settings.ini do jogo antes de abrir; o resto fica como esta.
# Numa RX 7600 (Series S, upscaler a 0.5, texturas 1 abaixo) o jogo usou 7,9 GB num orcamento de 7,1
# e a placa ficou 97% ocupada a 8-17 fps; sombras com ray tracing, volumetricos e reflexos sao os mais
# pesados na GPU, e as texturas de pessoas e veiculos na VRAM. menu: nada gravado (o F10 decide).
# Volumetricos em medium (1.1): em low a nevoa vira manchas de "fumaca" dentro de casas e lojas.
$leve = [ordered]@{
    rt_directional_shadows = 'low'; rt_local_shadows = 'low'; rt_dynamic_shadows = 'off'; rt_lod_light_shadows = 'off'
    bvh_quality = 'low'; volumetrics_quality = 'medium'; volumetrics_lighting_quality = 'medium'
    reflection_quality = 'low'; mirror_quality = 'low'; shadow_soft_shadows = 'low'; local_shadow_quality = 'medium'
    global_illumination_quality = 'medium'; subsurface_scatter_quality = 'medium'; deepsurface_quality = 'medium'
    people_texture_limit = 'medium'; people_props_texture_limit = 'medium'; vehicle_texture_limit = 'medium'
    hair_gpu_memory_budget = 'medium'
}
# console: as mesmas opcoes no valor que o jogo usa no Xbox (default). menu: nada gravado, salvo desfazer um leve
# que ficou inteiro no arquivo: sem isso, sair do leve nao mudava a imagem.
$perfil = $opt['perfil_grafico']
$sdir = Join-Path $here 'data\7952987A'
$sfile = Join-Path $sdir 'settings.ini'
$lines = [System.Collections.Generic.List[string]]::new()
if (Test-Path $sfile) { foreach ($l in [IO.File]::ReadAllLines($sfile)) { $lines.Add($l) } }
$at = @{}
for ($n = 0; $n -lt $lines.Count; $n++) {
    if ($lines[$n] -match '^\s*(\w+)\s*=\s*(.*?)\s*$' -and $leve.Contains($Matches[1])) { $at[$Matches[1]] = @($n, $Matches[2]) }
}
# Os volumetricos nao contam: ate a 1.0 o leve os gravava em low.
$sobra = $perfil -eq 'menu' -and -not ($leve.Keys | Where-Object { $_ -notlike 'volumetrics*' -and "$(if ($at[$_]) { $at[$_][1] })" -ne $leve[$_] })
if ($perfil -eq 'leve' -or $perfil -eq 'console' -or $sobra) {
    New-Item -ItemType Directory -Force $sdir | Out-Null
    foreach ($k in $leve.Keys) {
        $line = "$k = $(if ($perfil -eq 'leve') { $leve[$k] } else { 'default' })"
        if ($at[$k]) { $lines[$at[$k][0]] = $line } elseif ($perfil -eq 'leve') { $lines.Add($line) }
    }
    [IO.File]::WriteAllLines($sfile, $lines, [Text.UTF8Encoding]::new($false))
}

# benchmark.cmd: a mesma rota do VIrage (github.com/VIrage-bench/VIrage, GPL-3) com estas opcoes,
# o cache de shaders e o settings.ini desta pasta; o jogo nao salva nada. Resultados em bench\.
if ($Bench) {
    $virage = Join-Path $here 'virage'
    if (-not (Test-Path (Join-Path $virage 'record.py'))) { throw "no VIrage in $virage" }
    if (-not (Get-Command uv -ErrorAction SilentlyContinue)) { throw 'uv nao instalado: winget install --id astral-sh.uv -e' }
    $runs = Join-Path $here 'bench'
    New-Item -ItemType Directory -Force $env:LARP_CACHE_DIR, $runs | Out-Null
    $vargs = @('run', '--locked', 'python', 'record.py', '--track', $Bench, '--executable', $exe, '--game', $title,
        '--cache', $env:LARP_CACHE_DIR, '--runs', $runs, '--title-settings', (Join-Path $env:LARP_DATA_DIR '7952987A'))
    if ($SeriesS) { $vargs += @('--arg=--console', '--arg=series-s') }
    if ($opt['stream_budget'] -ne 'default') { $vargs += @('--arg=--stream-budget', "--arg=$($opt['stream_budget'])") }
    Write-Host "Lokes benchmark: $Exe, rota $Bench, resultados em $runs"
    Push-Location $virage
    try {
        & uv run --locked python prepare_tools.py
        if ($LASTEXITCODE) { throw "prepare_tools.py: exit $LASTEXITCODE" }
        & uv @vargs
        $code = $LASTEXITCODE
    } finally { Pop-Location }
    Write-Host "exit $code"
    exit $code
}

$logs = Join-Path $here 'logs'
New-Item -ItemType Directory -Force $env:LARP_CACHE_DIR, $env:LARP_DATA_DIR, $logs | Out-Null
$log = Join-Path $logs 'play.log'
# O log da partida anterior fica como play-anterior.log (e um .err que nao foi juntado, como play-anterior.err).
if (Test-Path $log) {
    Move-Item -LiteralPath $log (Join-Path $logs 'play-anterior.log') -Force
    # O .err que esta la e de uma partida mais antiga: ficaria junto do log errado.
    Remove-Item -LiteralPath (Join-Path $logs 'play-anterior.err') -Force -ErrorAction SilentlyContinue
}
if (Test-Path "$log.err") { Move-Item -LiteralPath "$log.err" (Join-Path $logs 'play-anterior.err') -Force }
$notas = Join-Path $logs 'play.opcoes'
if (Test-Path $notas) { Move-Item -LiteralPath $notas (Join-Path $logs 'play-anterior.opcoes') -Force }
else { Remove-Item -LiteralPath (Join-Path $logs 'play-anterior.opcoes') -Force -ErrorAction SilentlyContinue }
[IO.File]::WriteAllLines($notas, [string[]]$pedido)
Set-Location $here
$args_ = @('run', "`"$title`"", '--execute')
if ($SeriesS) { $args_ += @('--console', 'series-s') }
if ($opt['stream_budget'] -ne 'default') { $args_ += @('--stream-budget', $opt['stream_budget']) }
$args_ += '--'
if (-not $Intro) { $args_ += '-skipToIIS' }
Write-Host "Lokes - port AMD do larp (creditos em CREDITOS.txt)"
Write-Host "game: $title, as an Xbox Series $(if ($SeriesS) { 'S' } else { 'X' })"
Write-Host "Nitidez (anti-ghosting): $($opt['nitidez']); VRS: $($opt['vrs']); Modo Turbo: $($opt['turbo']); resolucao dinamica: $($opt['resolucao_dinamica']); Raio-X: $($opt['raio_x'])"
Write-Host "options.ini: $($opt['frame_rate']) frames a second, stream budget $($opt['stream_budget'])"
if ($vramGB -gt 0) { Write-Host "VRAM: $vramGB GB, mips guardados: $($opt['kept_mips_mb']) MB" }
Write-Host "perfil grafico: $($opt['perfil_grafico'])"
Write-Host "imagem: upscaler $($opt['upscaler_mode']), geracao de quadros $($opt['frame_generation']) ($gen), texturas $($opt['texture_detail']) (menu = o que estiver no F10)"
Write-Host "dstorage: $($opt['dstorage_workers']) threads, staging $($opt['dstorage_staging_mb']) MB"
Write-Host "log:  $log"
$p = Start-Process -FilePath $exe -ArgumentList $args_ -NoNewWindow -PassThru `
    -RedirectStandardOutput $log -RedirectStandardError "$log.err"
$null = $p.Handle
$p.WaitForExit()
# Junta o log; se play.log estiver aberto em outro programa, tenta de novo e, no fim, mantem o .err.
$merged = $false
for ($i = 0; $i -lt 10 -and -not $merged; $i++) {
    try { Get-Content "$log.err" | Add-Content $log -ErrorAction Stop; $merged = $true } catch { Start-Sleep -Milliseconds 500 }
}
if ($merged) { Remove-Item -LiteralPath "$log.err" } else { Write-Host "play.log em uso: o log desta sessao ficou em $log.err" }
Write-Host "exit $($p.ExitCode)"
exit $p.ExitCode
