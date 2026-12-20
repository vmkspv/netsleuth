#!/bin/bash

GREEN='\033[0;32m'
BLUE='\033[0;94m'
GRAY='\033[0;37m'
NC='\033[0m'

print_step() { echo -e "${BLUE}[*]${NC} $1"; }
print_success() { echo -e "${GREEN}[✓]${NC} $1"; }
print_info() { echo -e "${GRAY}[i]${NC} $1"; }

cd "$(dirname "$0")/.."

print_step "Updating POTFILES..."
{
    echo "data/io.github.vmkspv.netsleuth.desktop.in"
    echo "data/io.github.vmkspv.netsleuth.metainfo.xml.in"
    find src -type f -name "*.rs" -print0 | xargs -0 grep -l 'gettext('
    find src -type f -name "*.blp"
} | sort > po/POTFILES
print_success "POTFILES updated successfully."

print_step "Extracting translatable strings..."
xgettext --files-from=po/POTFILES \
         --from-code=UTF-8 \
         --output=po/netsleuth.pot \
         --package-name=netsleuth \
         --copyright-holder="Vladimir Kosolapov" \
         --msgid-bugs-address="https://github.com/vmkspv/netsleuth/issues" \
         --add-comments=Translators \
         --keyword=_ \
         --keyword=gettext \
         --keyword=C_:1c,2 \
         --keyword=N_ \
         --keyword=Q_ \
         2>/dev/null

print_step "Updating POT creation date..."
sed -i 's/^"POT-Creation-Date:.*/"POT-Creation-Date: '"$(date +'%Y-%m-%d %H:%M%z')"'\\n"/' po/netsleuth.pot

print_success "netsleuth.pot updated successfully."
print_info "Total translatable strings: $(grep -c msgid po/netsleuth.pot)"
