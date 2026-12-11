# XoomIt — automação de build, testes, pacotes e documentação.
#
# Funciona em três hosts:
#   - Windows (GNU Make 4.x; as receitas rodam no PowerShell)
#   - macOS   (make do Xcode CLT ou GNU Make; as receitas rodam no /bin/sh)
#   - Linux   (GNU Make; as receitas rodam no /bin/sh)
# Sem GNU Make no Windows, use o wrapper equivalente:  .\make.ps1 <alvo>
#
# Alvos que exigem um host específico falham com mensagem clara em vez de
# fingir sucesso (ex.: `make package-macos` no Windows).

VERSION := 0.2.0
ZOOMIT  ?= ZoomIt64.exe   # na raiz do repositório

ifeq ($(OS),Windows_NT)
  HOST := windows
  # O GNU Make do Chocolatey é 32-bit: sem isto o PowerShell abriria em WOW64
  # (ProgramFiles apontaria para "Program Files (x86)").
  ifdef PROCESSOR_ARCHITEW6432
    PWSH := $(subst \,/,$(or $(SystemRoot),$(SYSTEMROOT),C:/Windows))/Sysnative/WindowsPowerShell/v1.0/powershell.exe
  else
    PWSH := powershell.exe
  endif
  SHELL := $(PWSH)
  .SHELLFLAGS := -NoProfile -ExecutionPolicy Bypass -Command
  # Dentro do shell (já 64-bit), "powershell.exe" resolve para o 64-bit.
  PSF := powershell.exe -NoProfile -ExecutionPolicy Bypass -File
  PYTHON ?= python
  NEED_MAC = $(error Este alvo exige um Mac (macOS). Host atual: Windows)
  NEED_LINUX = $(error Este alvo exige Linux. Host atual: Windows)
  NEED_WIN =
else
  UNAME_S := $(shell uname -s)
  ifeq ($(UNAME_S),Darwin)
    HOST := macos
  else ifeq ($(UNAME_S),Linux)
    HOST := linux
  else
    HOST := other
  endif
  PYTHON ?= python3
  NEED_WIN = $(error Este alvo exige Windows. Host atual: $(UNAME_S))
  NEED_MAC = $(if $(filter macos,$(HOST)),,$(error Este alvo exige um Mac (macOS). Host atual: $(UNAME_S)))
  NEED_LINUX = $(if $(filter linux,$(HOST)),,$(error Este alvo exige Linux. Host atual: $(UNAME_S)))
endif

.PHONY: help doctor doctor-windows doctor-macos doctor-linux setup-windows setup-macos setup-linux \
        reference-info rea-check ghidra-check \
        build build-windows build-macos build-linux check-macos check-linux run test \
        smoke-windows smoke-linux selftest-linux test-linux-docker lint fmt fmt-check \
        package-windows package-macos package-linux install-macos uninstall-macos \
        install-linux uninstall-linux package-linux-docker set-version publish \
        release checksums docs diagrams icons clean

help:
	@echo 'XoomIt $(VERSION) - host detectado: $(HOST)'
	@echo ''
	@echo 'Diagnostico:  doctor | doctor-windows | doctor-macos | doctor-linux'
	@echo 'Setup:        setup-windows | setup-macos | setup-linux | setup-linux DEPS=1 (instala pacotes com sudo)'
	@echo 'Analise:      reference-info | reference-info ZOOMIT=caminho | rea-check | ghidra-check'
	@echo 'Build:        build | build-windows | build-macos | build-linux | check-macos | check-linux (type-check cruzado)'
	@echo 'Execucao:     run'
	@echo 'Qualidade:    test | smoke-windows (E2E, usa mouse/teclado) | lint | fmt | fmt-check'
	@echo 'Linux:        smoke-linux (E2E em Xvfb) | selftest-linux | test-linux-docker (qualquer host com Docker)'
	@echo 'Pacotes:      package-windows | package-macos | package-linux (tar.gz + .deb)'
	@echo 'Mac local:    install-macos | install-macos RESET=1 | uninstall-macos | uninstall-macos PURGE=1'
	@echo 'Linux local:  install-linux | install-linux AUTOSTART=1 | uninstall-linux | uninstall-linux PURGE=1'
	@echo 'Release:      release | checksums'
	@echo 'Versao:       set-version VERSION=x.y.z (troca a versao em todos os arquivos)'
	@echo 'Downloads:    publish VERSION=x.y.z (pacotes deste host em downloads/, commit, tag e push) | publish NO_PUSH=1 | NO_LINUX=1'
	@echo '              package-linux-docker [PLATFORM=linux/amd64|linux/arm64] (pacote Linux em container)'
	@echo 'Docs:         docs | diagrams | icons'
	@echo 'Limpeza:      clean'

# ---------------------------------------------------------------- diagnóstico
ifeq ($(HOST),windows)
doctor: doctor-windows
else ifeq ($(HOST),linux)
doctor: doctor-linux
else
doctor: doctor-macos
endif

doctor-windows:
	$(NEED_WIN)$(PSF) scripts/setup/doctor-windows.ps1

doctor-macos:
	$(NEED_MAC)sh scripts/setup/doctor-macos.sh

doctor-linux:
	$(NEED_LINUX)sh scripts/setup/doctor-linux.sh

# ---------------------------------------------------------------------- setup
setup-windows:
	$(NEED_WIN)$(PSF) scripts/setup/setup-windows.ps1

setup-macos:
	$(NEED_MAC)sh scripts/setup/setup-macos.sh

# Componentes do rustup. DEPS=1 instala também os pacotes do sistema (apt/dnf/pacman, com sudo).
setup-linux:
	$(NEED_LINUX)sh scripts/setup/setup-linux.sh $(if $(DEPS),--deps,)

# -------------------------------------------------------------------- análise
reference-info:
	$(NEED_WIN)$(PSF) scripts/analysis/reference-info.ps1 -Path "$(ZOOMIT)"

rea-check:
	$(NEED_WIN)$(PSF) scripts/analysis/tools-check.ps1 -Tool rea

ghidra-check:
	$(NEED_WIN)$(PSF) scripts/analysis/tools-check.ps1 -Tool ghidra

# ---------------------------------------------------------------------- build
build:
	cargo build --release --workspace

build-windows:
	$(NEED_WIN)cargo build --release --workspace --target x86_64-pc-windows-msvc

build-macos:
	$(NEED_MAC)cargo build --release --workspace --target aarch64-apple-darwin

build-linux:
	$(NEED_LINUX)cargo build --release --workspace

# Verificação de tipos do backend macOS a partir de qualquer host (não linka,
# não executa; NÃO substitui o teste em um Mac real).
check-macos:
	cargo check -p xoomit --target aarch64-apple-darwin
	cargo clippy -p xoomit --target aarch64-apple-darwin -- -D warnings

# Verificação de tipos do backend Linux a partir de qualquer host (requer
# `rustup target add x86_64-unknown-linux-gnu`; não linka nem executa).
# Para compilar, testar e rodar o E2E de verdade fora do Linux: test-linux-docker.
LINUX_TARGET ?= x86_64-unknown-linux-gnu
check-linux:
	cargo check -p xoomit --all-targets --target $(LINUX_TARGET)
	cargo clippy -p xoomit --all-targets --target $(LINUX_TARGET) -- -D warnings

run:
	cargo run --release -p xoomit

# ------------------------------------------------------------------ qualidade
test:
	cargo test --workspace

smoke-windows:
	$(NEED_WIN)$(PSF) scripts/test/windows-smoke.ps1

# E2E num servidor X virtual (Xvfb): não toca na sua sessão gráfica.
smoke-linux:
	$(NEED_LINUX)cargo build -p xoomit
	sh scripts/test/linux-smoke.sh $${CARGO_TARGET_DIR:-target}/debug/xoomit

# Confere empiricamente o formato de pixel do servidor X atual (PutImage -> GetImage).
selftest-linux:
	$(NEED_LINUX)cargo run -p xoomit -- --selftest-pixels

# clippy + testes + build + pacotes + E2E em Xvfb dentro de um container Debian.
test-linux-docker:
	sh scripts/test/linux-docker.sh

lint:
	cargo clippy --workspace --all-targets -- -D warnings

fmt:
	cargo fmt --all

fmt-check:
	cargo fmt --all -- --check

# -------------------------------------------------------------------- pacotes
package-windows:
	$(NEED_WIN)$(PSF) scripts/release/package-windows.ps1 -Version $(VERSION)

package-macos:
	$(NEED_MAC)sh scripts/release/package-macos.sh $(VERSION)

package-linux:
	$(NEED_LINUX)sh scripts/release/package-linux.sh $(VERSION)

# Remove a versão anterior, assina com o certificado de desenvolvimento (se
# houver) e instala em /Applications. RESET=1 zera a permissão de Gravação de Tela.
install-macos:
	$(NEED_MAC)sh scripts/release/install-macos.sh $(VERSION) $(if $(RESET),--reset,)

# Remove o app e zera as permissões (TCC). PURGE=1 apaga também settings/log.
uninstall-macos:
	$(NEED_MAC)sh scripts/release/uninstall-macos.sh $(if $(PURGE),--purge,)

# Instala em ~/.local (sem sudo), com .desktop e ícones. AUTOSTART=1 inicia com a sessão.
install-linux:
	$(NEED_LINUX)sh scripts/release/install-linux.sh $(VERSION) $(if $(AUTOSTART),--autostart,)

# Remove a instalação por usuário. PURGE=1 apaga também ~/.config/XoomIt.
uninstall-linux:
	$(NEED_LINUX)sh scripts/release/uninstall-linux.sh $(if $(PURGE),--purge,)

# Pacote Linux (tar.gz + .deb) num container, a partir de qualquer host com Docker.
PLATFORM ?= linux/amd64
package-linux-docker:
	sh scripts/release/package-linux-docker.sh $(VERSION) $(PLATFORM)

# Troca a versão em Cargo.toml/lock, Makefile, make.ps1, recursos do .exe e CHANGELOG.
set-version:
	$(PYTHON) scripts/release/release.py version $(VERSION)

# Gera os pacotes deste host (no Mac: macOS + Linux via Docker), copia para
# downloads/, atualiza os links do README e faz commit, tag v$(VERSION) e push.
# Rode com a mesma VERSION no Windows para acrescentar o pacote do Windows.
publish:
	$(PYTHON) scripts/release/release.py publish $(VERSION) $(if $(NO_PUSH),--no-push,) $(if $(NO_LINUX),--no-linux,)

ifeq ($(HOST),windows)
release: fmt-check lint test package-windows checksums
else ifeq ($(HOST),linux)
release: fmt-check lint test package-linux checksums
else
release: fmt-check lint test package-macos checksums
endif

checksums:
ifeq ($(HOST),windows)
	$(PSF) scripts/release/checksums.ps1
else
	sh scripts/release/checksums.sh
endif

# --------------------------------------------------------------- documentação
docs:
	cargo doc --workspace --no-deps
	$(PYTHON) scripts/build/check_docs.py

diagrams:
ifeq ($(HOST),windows)
	$(PSF) scripts/build/export-diagrams.ps1
else
	sh scripts/build/export-diagrams.sh
endif

icons:
	cargo run --release -p xoomit-render --example make_icons

# -------------------------------------------------------------------- limpeza
clean:
	cargo clean
ifeq ($(HOST),windows)
	if (Test-Path dist) { Remove-Item -Recurse -Force dist }
else
	rm -rf dist
endif
