#!/usr/bin/env bash
# Exercise only disposable projects, including an earlier customized installation.
set -euo pipefail
[[ ${GITHUB_ACTIONS:-} == true && $RUNNER_OS == Linux ]]
checkout=$PWD
project=$(mktemp -d "$RUNNER_TEMP/کتاب مصور.XXXXXXXX")
trap 'rm -rf -- "$project"' EXIT
cd "$project"
unzip -q "$checkout"/dist/*-portable.zip
printf 'original chapter\n' > chapter.txt
target="$project/.kiro/skills/revayat-comic"
ln -s "$checkout/bin/revayat-comic" 'pinned installer'
copy_skill() {
    REVAYAT_BIN='pinned installer' bash "$project/revayat-comic/install/install.sh" \
        --agent kiro --scope project --path "$project" "$@"
}
copy_skill
diff -qr "$target" "$checkout/skills/revayat-comic"
printf 'keep this edit\n' >> "$target/SKILL.md"
cp "$target/SKILL.md" original.md
if copy_skill; then
    echo "Overwrote an existing install without approval" >&2
    exit 1
fi
cmp original.md "$target/SKILL.md"
copy_skill --force
diff -qr "$target" "$checkout/skills/revayat-comic"
# Roll back from the installer's saved copy. Retain both until verified.
backups=("$project"/.revayat-comic-installer/tx-*/backup-*/SKILL.md)
[[ ${#backups[@]} == 1 ]]
cmp original.md "${backups[0]}"
mv "$target" "$project/new-copy"
mv "$(dirname "${backups[0]}")" "$target"
cmp original.md "$target/SKILL.md"
mv "$target" "$project/removed-copy"
[[ ! -e $target && $(cat chapter.txt) == "original chapter" ]]
