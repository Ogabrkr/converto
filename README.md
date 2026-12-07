<div align="center">

<img src="design/icon.png" width="96" alt="Ícone do Converto">

# Converto

**Converta, edite e transcreva arquivos sem sair do seu computador.**

Áudio, vídeo, imagem, documentos e PDF, pelo botão direito ou arrastando para a janela.<br>
Nada é enviado para a internet.

[![Última versão](https://img.shields.io/github/v/release/Ogabrkr/converto?label=vers%C3%A3o&color=2e5be8)](https://github.com/Ogabrkr/converto/releases/latest)
[![Windows 10 e 11](https://img.shields.io/badge/Windows-10%20%7C%2011-2e5be8)](#instalação)
[![Licença MIT](https://img.shields.io/badge/licen%C3%A7a-MIT-2e5be8)](LICENSE)
[![Feito com Tauri](https://img.shields.io/badge/feito%20com-Tauri%202-24c8db)](https://tauri.app)

[**Baixar para Windows**](https://github.com/Ogabrkr/converto/releases/latest) · [Recursos](#recursos) · [Formatos](#formatos) · [Desenvolvimento](#desenvolvimento)

<br>

<img src="docs/screenshots/converter.png" width="860" alt="Tela principal do Converto com uma fila de arquivos sendo convertidos">

</div>

## Por que o Converto

A maioria dos conversores ou manda seus arquivos para um servidor, ou exige programas pesados e cheios de opções. O Converto faz o trabalho no próprio PC, com um instalador de **2 MB**, e aparece onde você já está: no menu do botão direito do Windows.

- **Privado** — tudo roda localmente, inclusive a transcrição de voz e o reconhecimento de texto.
- **Leve** — cada motor (FFmpeg, PDFium, whisper.cpp) só é baixado na primeira vez que for necessário.
- **Seguro com o original** — o arquivo de origem nunca é alterado; o resultado sai ao lado, como `foto (sem dados).jpg`.
- **Rápido** — conversões em paralelo e vídeo sem recodificar quando possível (mkv → mp4 em segundos, sem perda).

## Recursos

### Converter
Arraste arquivos, escolha uma pasta inteira (com filtro por tipo e subpastas) ou cole com **Ctrl+V** — até um print da tela. Cada tipo de arquivo tem um formato de destino padrão e dá para trocar em lote.

### Botão direito
*Converter com Converto* aparece no menu de contexto do Explorer com as opções que fazem sentido para cada tipo. Uma janelinha mostra o progresso e some quando termina. Selecionou vários PDFs? *Juntar* aparece no mesmo menu.

### Ações rápidas
| | |
|---|---|
| **Cortar trecho** | escolha início e fim com prévia do áudio ou vídeo |
| **Caber em X MB** | 16 MB (WhatsApp), 10 MB (Discord), 25 MB (e-mail) |
| **Remover dados pessoais** | GPS, modelo da câmera, autor, título e afins |

### Editor de PDF
Mude **o texto que já está escrito** — o parágrafo se reorganiza sozinho, mantendo fonte e alinhamento. Escreva, assine, use caneta e marca-texto, desenhe formas, aplique corretivo, insira imagens e preencha formulários. Desfazer ilimitado e atalhos de teclado.

<img src="docs/screenshots/editor.png" width="860" alt="Editor de PDF do Converto com um contrato aberto">

### Ferramentas de PDF
Juntar, dividir, organizar páginas (arrastar, girar, apagar), imagens em PDF, PDF em imagens ou texto, proteger com senha, tirar a senha, comprimir e **tornar pesquisável** — o OCR do próprio Windows reconhece o texto de páginas escaneadas.

### Transcrever
Áudio e vídeo viram texto (`.txt`) ou legenda (`.srt`) com o [whisper.cpp](https://github.com/ggerganov/whisper.cpp), em dois níveis de qualidade e vários idiomas.

### Pasta mágica
Escolha uma pasta e uma regra — *"quando chegar imagem, converter para JPG"*. Tudo que cair nela é convertido sozinho para a subpasta `Convertidos`, mesmo com a janela fechada.

<table>
  <tr>
    <td><img src="docs/screenshots/pdf.png" alt="Ferramentas de PDF"></td>
    <td><img src="docs/screenshots/transcrever.png" alt="Tela de transcrição"></td>
  </tr>
  <tr>
    <td><img src="docs/screenshots/pasta-magica.png" alt="Pasta mágica"></td>
    <td><img src="docs/screenshots/converter-escuro.png" alt="Tema escuro"></td>
  </tr>
</table>

### Idiomas
Português, English, Español, Français e Deutsch. No automático segue o idioma do Windows; trocar em **Ajustes → Idioma** muda na hora a interface, o menu do botão direito, a bandeja, as mensagens de erro e o nome dos arquivos gerados (`foto (sem dados).jpg` vira `foto (no data).jpg`).

Tema claro, escuro ou automático, seis cores de destaque, histórico das conversões e ícone na bandeja do sistema.

## Instalação

1. Baixe o `Converto_x.y.z_x64-setup.exe` na [página de versões](https://github.com/Ogabrkr/converto/releases/latest).
2. Execute. A instalação é só para o seu usuário e **não pede administrador**.
3. Clique com o botão direito em qualquer arquivo → *Converter com Converto*. No Windows 11 o menu fica em *Mostrar mais opções*.

> [!NOTE]
> O instalador ainda não é assinado digitalmente, então o Windows pode mostrar *"O Windows protegeu o computador"*. Clique em **Mais informações → Executar assim mesmo**.

**Requisitos:** Windows 10 ou 11, 64 bits. O WebView2 já vem no Windows 11 e é instalado automaticamente no 10, se faltar.

## Formatos

| Tipo | Entrada | Saída |
|---|---|---|
| Áudio | mp3, wav, flac, m4a, aac, ogg, opus, wma, aiff, amr | mp3, wav, flac, m4a, ogg, opus, txt/srt |
| Vídeo | mp4, mkv, webm, mov, avi, wmv, flv, m4v, 3gp, mpg, ts | mp4, mkv, webm, mov, gif, mp3/m4a, txt/srt |
| Imagem | png, jpg, webp, bmp, tiff, gif, ico, avif | png, jpg, webp, bmp, tiff, ico, pdf |
| PDF | pdf | png, jpg, txt, pdf comprimido, pdf pesquisável |
| Documento | docx, doc, odt, rtf, txt | pdf, docx, odt |
| Planilha | xlsx, xls, ods, csv | pdf, xlsx, ods, csv |
| Apresentação | pptx, ppt, odp | pdf, pptx, odp |

### Motores sob demanda

| Motor | Tamanho | Usado para |
|---|---|---|
| [FFmpeg](https://ffmpeg.org) | 28 MB | áudio, vídeo e imagem (usa o do sistema, se houver) |
| [PDFium](https://pdfium.googlesource.com/pdfium/) | 4 MB | ferramentas e editor de PDF |
| [whisper.cpp](https://github.com/ggerganov/whisper.cpp) | 9 MB | transcrição |
| Modelo de voz Whisper | 57 MB ou 181 MB | transcrição rápida ou precisa |
| [LibreOffice](https://www.libreoffice.org) | ~350 MB, via `winget` | Word, Excel e PowerPoint |

Os downloads são verificados por SHA-256. O OCR usa o `Windows.Media.Ocr`, que já vem no sistema.

## Desenvolvimento

**Stack:** [Tauri 2](https://tauri.app) (Rust) no backend e [SvelteKit](https://svelte.dev) com Svelte 5 na interface.

**Pré-requisitos:** Node.js 20+, Rust estável e as [dependências do Tauri para Windows](https://tauri.app/start/prerequisites/).

```powershell
npm install
npm run tauri dev          # app em modo de desenvolvimento
npm run check              # tipos da interface + traduções (scripts/check-i18n.mjs)
cd src-tauri; cargo test   # testes do backend
npm run tauri build        # instalador em src-tauri/target/release/bundle/nsis
```

Os testes que usam o PDFium de verdade ficam desligados por padrão:

```powershell
$env:PDFIUM_DIR = "pasta com pdfium.dll"; $env:OUT_DIR_TEST = "pasta de saída"
cargo test -- --ignored integracao_pdfium
```

<details>
<summary><b>Estrutura do projeto</b></summary>

```
src/                    interface (SvelteKit)
  lib/                  telas, componentes e estado
  routes/               janela principal e janelinha de progresso
src-tauri/src/
  queue.rs              fila em paralelo: conversões, cortes, transcrição
  formats.rs            o que cada tipo de arquivo pode virar
  pdf.rs                ferramentas e editor de PDF (PDFium)
  ocr.rs                reconhecimento de texto do Windows
  meta.rs               remoção de dados pessoais
  watch.rs              pasta mágica
  modules.rs            download e verificação dos motores
  shell_menu.rs         menu do botão direito
  store.rs              configurações e histórico
```

</details>

<details>
<summary><b>Linha de comando</b></summary>

É o que o menu do botão direito chama, e pode ser usado em scripts:

```
converto.exe --to mp3 "arquivo.opus"      converte mostrando só a janelinha
converto.exe --to trim "video.mp4"        abre a escolha do trecho
converto.exe --merge "a.pdf" "b.pdf"      junta os PDFs
converto.exe --edit "arquivo.pdf"         abre o editor de PDF
converto.exe --open "arquivo ou pasta"    abre o app com aquilo na lista
converto.exe --hidden                     inicia só na bandeja
converto.exe --register-shell             recria o menu do botão direito
converto.exe --unregister-shell           remove o menu
```

O menu é registrado em `HKCU\Software\Classes`, por isso não precisa de administrador.

</details>

## Limitações conhecidas

- O editor reorganiza o texto dentro de um parágrafo, não entre parágrafos ou colunas.
- Texto novo escrito em página girada não pode ser editado depois (só desfeito).
- Conversões de Word, Excel e PowerPoint dependem do LibreOffice instalado.
- Por enquanto, só Windows.

## Licença

O código do Converto está sob a [licença MIT](LICENSE).

Os motores baixados têm licenças próprias: FFmpeg (build *essentials* de [gyan.dev](https://www.gyan.dev/ffmpeg/builds/), GPL v3, redistribuída via [ffmpeg-static](https://github.com/eugeneware/ffmpeg-static)), PDFium (BSD-3), whisper.cpp e modelos Whisper (MIT) e LibreOffice (MPL 2.0).
