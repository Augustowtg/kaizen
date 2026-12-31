# Instala o Terra no Windows a partir de uma release do GitHub:
#   irm https://raw.githubusercontent.com/Augustowtg/terra-ide/main/install.ps1 | iex
# Sem mais nada vem a última versão. Para escolher uma, defina antes:
#   $env:TERRA_REF = 'v0.0.1'
# No Git Bash, use o install.sh, que roda este script.
# Baixa o instalador, confere se ele chegou inteiro e instala em modo silencioso,
# só para o usuário atual. Instalar por cima atualiza o Terra e não mexe nos
# dados em %APPDATA%. No fim, põe a pasta do Terra no fim do PATH do usuário,
# para o comando `terra` abrir o app, sem passar na frente de outro `terra`.
#
# Tudo fica dentro de um bloco: com `irm | iex` o script roda na sessão de quem
# chamou, que não deve herdar variáveis nem ser fechada por um `exit`.
& {
    $ErrorActionPreference = 'Stop'
    # A barra de progresso deixa o download do Windows PowerShell muito lento.
    $ProgressPreference = 'SilentlyContinue'

    $repo = 'Augustowtg/terra-ide'
    $releases = "https://github.com/$repo/releases"

    # Uma entrada do PATH pronta para comparar: sem aspas, expandida e sem a barra final.
    function ConvertTo-PathEntry([string]$entry) {
        [Environment]::ExpandEnvironmentVariables($entry.Trim().Trim('"')).TrimEnd('\')
    }

    # Acrescenta a pasta ao fim do Path guardado na chave, se ainda não estiver lá.
    # O valor é lido sem expandir e gravado com o mesmo tipo: o que já existia fica
    # igual. Não é `setx`, que corta valores longos.
    function Add-TerraToPath([Microsoft.Win32.RegistryKey]$key, [string]$dir) {
        $path = [string]$key.GetValue('Path', '', 'DoNotExpandEnvironmentNames')
        $wanted = ConvertTo-PathEntry $dir
        if ($path.Split(';') | Where-Object { (ConvertTo-PathEntry $_) -eq $wanted }) { return $false }
        $kind = if ($key.GetValueNames() -contains 'Path') { $key.GetValueKind('Path') } else { 'ExpandString' }
        $separator = if ($path -and -not $path.EndsWith(';')) { ';' } else { '' }
        $key.SetValue('Path', "$path$separator$dir", $kind)
        return $true
    }

    # O arquivo que responde por `terra` num PATH: a primeira pasta que tem um.
    function Find-TerraCommand([string]$path) {
        $extensions = @('.ps1') + "$env:PATHEXT".Split(';')
        foreach ($entry in $path.Split(';')) {
            $folder = ConvertTo-PathEntry $entry
            if (-not $folder) { continue }
            foreach ($extension in $extensions) {
                $file = "$folder\terra$($extension.ToLower())"
                if ([IO.File]::Exists($file)) { return $file }
            }
        }
    }

    # Deixa o app instalado disponível como `terra` e diz como abri-lo.
    function Register-TerraCommand {
        # A pasta vem do registro de desinstalação, que o instalador grava entre aspas.
        $uninstall = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Terra'
        $dir = "$((Get-ItemProperty $uninstall).InstallLocation)".Trim('"')
        $exe = "$dir\terra.exe"
        if (-not $dir -or -not [IO.File]::Exists($exe)) { throw "Não achei o terra.exe em '$dir'." }

        $key = [Microsoft.Win32.Registry]::CurrentUser.CreateSubKey('Environment')
        try {
            $added = Add-TerraToPath $key $dir
            $userPath = [string]$key.GetValue('Path', '')
        } finally {
            $key.Close()
        }
        # Apagar uma variável que não existe avisa o Windows de que o ambiente mudou:
        # sem isso, um terminal novo só veria o PATH depois de sair e entrar de novo.
        if ($added) { [Environment]::SetEnvironmentVariable('TERRA_PATH_REFRESH', $null, 'User') }
        # Vale já para esta janela do PowerShell.
        if (($env:Path.Split(';') | ForEach-Object { ConvertTo-PathEntry $_ }) -notcontains (ConvertTo-PathEntry $dir)) {
            $env:Path = "$($env:Path.TrimEnd(';'));$dir"
        }

        # Num terminal novo, o PATH da máquina vem antes do PATH do usuário.
        $first = Find-TerraCommand "$([Environment]::GetEnvironmentVariable('Path', 'Machine'));$userPath"
        if ($first -and $first -ne $exe) {
            Write-Warning "Já há outro 'terra' no PATH, e é ele que continua respondendo pelo comando: $first"
            Write-Host "Abra o Terra pelo menu Iniciar ou pelo caminho completo: $exe"
        } else {
            Write-Host 'Abra pelo menu Iniciar ou digite terra no PowerShell, no CMD ou no Git Bash.'
            Write-Host 'Se o terminal não enxergar o comando, abra um novo.'
        }
    }

    if ($env:OS -ne 'Windows_NT') { throw 'O Terra por enquanto só tem instalador para Windows.' }
    if (-not [Environment]::Is64BitOperatingSystem) { throw 'O Terra precisa de um Windows de 64 bits.' }
    [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12

    $ref = "$env:TERRA_REF".Trim()
    if ($ref -and $ref -cnotmatch '^v[0-9]+\.[0-9]+\.[0-9]+\z') {
        throw "TERRA_REF inválido: '$ref'. Use o formato vX.Y.Z (ex.: v0.0.1). Nada foi instalado."
    }
    $which = if ($ref) { "tags/$ref" } else { 'latest' }

    try {
        $release = Invoke-RestMethod "https://api.github.com/repos/$repo/releases/$which" -UseBasicParsing
    } catch {
        if ($_.Exception.Response.StatusCode.value__ -eq 404) {
            if ($ref) {
                throw "A versão $ref do Terra não foi encontrada ($releases). Nada foi instalado."
            }
            throw "Ainda não há release publicada do Terra ($releases). Nada foi instalado."
        }
        throw "Não foi possível consultar o GitHub: $($_.Exception.Message) Nada foi instalado."
    }

    # O nome é o que o release.yml publica: Terra_X.Y.Z_x64-setup.exe, da tag vX.Y.Z.
    $name = "Terra_$($release.tag_name -replace '^v')_x64-setup.exe"
    $asset = $release.assets | Where-Object { $_.name -eq $name } | Select-Object -First 1
    if (-not $asset) {
        throw "A release $($release.tag_name) não tem o instalador $name ($releases). Nada foi instalado."
    }

    # Pasta nova a cada vez, para não rodar um arquivo que já estava lá.
    $dir = Join-Path ([IO.Path]::GetTempPath()) "terra-install-$([Guid]::NewGuid())"
    New-Item -ItemType Directory -Path $dir | Out-Null
    try {
        $setup = Join-Path $dir $name
        Write-Host "Baixando o Terra $($release.tag_name)..."
        try {
            Invoke-WebRequest $asset.browser_download_url -OutFile $setup -UseBasicParsing
        } catch {
            throw "O download falhou: $($_.Exception.Message) Nada foi instalado."
        }

        $size = (Get-Item $setup).Length
        if ($size -ne $asset.size) {
            throw "O arquivo veio incompleto ($size de $($asset.size) bytes). Nada foi instalado; rode o comando de novo."
        }
        # O GitHub informa o SHA-256 de cada arquivo da release ("sha256:...").
        if ($asset.digest -like 'sha256:*' -and (Get-FileHash $setup -Algorithm SHA256).Hash -ne $asset.digest.Substring(7)) {
            throw 'O arquivo baixado não confere com o publicado na release. Nada foi instalado.'
        }

        # O instalador silencioso encerra, sem perguntar, todo processo terra.exe
        # do usuário: o app com agentes rodando, ou a CLI do terraforme.
        $running = @(Get-Process -Name terra -ErrorAction SilentlyContinue)
        if ($running) {
            $list = ($running | ForEach-Object { "  PID $($_.Id) $($_.Path)" }) -join "`n"
            throw "Há um terra.exe em execução, que o instalador encerraria:`n$list`nFeche e rode o comando de novo. Nada foi instalado."
        }

        Write-Host 'Instalando...'
        $process = Start-Process $setup -ArgumentList '/S' -Wait -PassThru
        if ($process.ExitCode -ne 0) {
            throw "O instalador terminou com o código $($process.ExitCode). Baixe e rode à mão: $releases"
        }
        Write-Host "Terra $($release.tag_name) instalado."
        # O app já está instalado: uma falha no PATH é só um aviso.
        try {
            Register-TerraCommand
        } catch {
            Write-Warning "Não foi possível criar o comando terra: $($_.Exception.Message)"
            Write-Host 'Abra o Terra pelo menu Iniciar.'
        }
    } finally {
        Remove-Item $dir -Recurse -Force -ErrorAction SilentlyContinue
    }
}
