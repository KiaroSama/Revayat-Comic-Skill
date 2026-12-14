# Revayat Comic in Pi

Pi reads `pi.skills` in the root `package.json`. This private package
provides one skill. There is no Pi extension to run from this directory.
Put the matching signed `revayat-comic` executable on `PATH` and check
`revayat-comic doctor --json`.

## Install a local package

Extract the portable ZIP to a permanent location. Point Pi at the
directory containing `package.json`, even when your working directory is
a chapter elsewhere.

```sh
pi install "/path/to/Revayat Comic/revayat-comic"
pi list
```

Pi 1.10.0 records a local path in the current profile. To limit the
registration to a trusted project, run the install there with `--local`
and use the same option when removing it. As a Git alternative, run
`pi install git:github.com/KiaroSama/Revayat-Comic-Skill`. Choose one source.

Start a fresh session and check that `/skill:revayat-comic` appears once
in the command list. Open `references/native-documents.md` and
`assets/fonts/Vazir-Regular.ttf` relative to the discovered skill.

## Update or remove

```sh
pi remove "/path/to/Revayat Comic/revayat-comic"
pi list
```

Use the exact source you installed, including the Git prefix for a
repository install. Removing a local registration leaves the source
directory intact. To upgrade, register the new verified directory after
removing the old registration. To roll back, reverse the change and
restore the matching CLI. Check the list again in a fresh session.

## Standalone alternative

The Revayat installer with `--agent pi --scope project` copies the skill
to `.pi/skills/revayat-comic/`. Use this route only when the package
is absent. To remove it, move that directory outside the skill search
path. Keep project settings, neighboring skills and chapter files.
