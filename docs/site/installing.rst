Installing STAMP
================

STAMP is a single program with nothing else to install. Download the
package for your system from the
`releases page <https://github.com/donovan-h-parks/STAMP/releases>`_,
unpack it, and run it.

.. list-table::
   :header-rows: 1
   :widths: 35 65

   * - Package
     - Contents
   * - ``stamp-<version>-linux-x86_64.tar.gz``
     - ``stamp`` (the application), ``stamp-cli`` (the command line
       program), a desktop entry and icon, example data
       (``EnterotypesArumugam`` and ``IronMineEdwards``)
   * - ``stamp-<version>-windows-x86_64.zip``
     - ``stamp.exe``, ``stamp-cli.exe``, example data
       (``EnterotypesArumugam`` and ``IronMineEdwards``)
   * - ``stamp-<version>-macos-arm64.zip`` (Apple silicon) and
       ``stamp-<version>-macos-x86_64.zip`` (Intel)
     - ``STAMP.app``, ``stamp-cli``, example data
       (``EnterotypesArumugam`` and ``IronMineEdwards``)

Each package also holds STAMP's licence (``LICENSE.txt``), the licences of
the libraries and fonts built into the programs
(``THIRD-PARTY-LICENSES.txt``, with those of STAMP's plot fonts in the
``fonts`` folder), and a list of the differences from STAMP 2
(``CHANGES_FROM_PYTHON.md``).

Desktop application
-------------------

**Linux.** Unpack the archive and run ``stamp``. The application needs
OpenGL, and a desktop environment that provides file dialogs (an "XDG
desktop portal"), as current GNOME, KDE and similar desktops do. The
programs are built against Ubuntu 22.04 and need a Linux distribution of
that age or newer; on older systems, build STAMP from source (below).

Nothing is installed for you. To start STAMP from the desktop's
applications menu, copy the programs, the desktop entry and the icon to
their usual places in your home folder, from the unpacked folder::

   mkdir -p ~/.local/bin ~/.local/share/applications ~/.local/share/icons/hicolor/64x64/apps
   cp stamp stamp-cli ~/.local/bin/
   cp stamp.desktop ~/.local/share/applications/
   cp stamp.png ~/.local/share/icons/hicolor/64x64/apps/

The desktop entry runs ``stamp``, so ``~/.local/bin`` must be on your
``PATH``. Most distributions add it once the folder exists, from the next
login; otherwise change the ``Exec=`` line of the copied ``stamp.desktop``
to the program's full path, such as ``Exec=/home/you/.local/bin/stamp %F``.

**Windows.** Unpack the zip file and run ``stamp.exe``. The program is not
yet signed, so Windows SmartScreen may warn the first time it is run;
choose *More info* and then *Run anyway*.

**macOS.** Unpack the zip file and move ``STAMP.app`` to your Applications
folder. The application is not yet signed by Apple, so the first time,
right-click (or Control-click) it and choose *Open*, then confirm. If macOS
reports that the application is damaged, remove the quarantine flag that was
set on the download::

   xattr -dr com.apple.quarantine STAMP.app

A profile and its metadata, or a saved session file (``.stm``), can also be
named when starting the application::

   stamp my_profile.spf my_metadata.tsv
   stamp my_analysis.stm

The profile can be in any format that **File > Load profile file** reads
(a BIOM table, a profiler's output and so on).

Command line program
--------------------

``stamp-cli`` is included in every desktop package. It runs the same
analyses without a window and writes tab-separated tables and plots; see
:doc:`command_line`. Check that it works with::

   stamp-cli --version

Building from source
--------------------

STAMP is written in `Rust <https://www.rust-lang.org>`_. With
`rustup <https://rustup.rs>`_ installed::

   git clone https://github.com/donovan-h-parks/STAMP.git
   cd STAMP
   cargo build --release -p stamp-gui -p stamp-cli

The programs are written to ``target/release/stamp`` and
``target/release/stamp-cli``. The compiler version is pinned by the
repository, and rustup installs it on first use. On Linux, building the
desktop application needs a C compiler, ``pkg-config``, and the development
files of xkbcommon, Wayland and OpenGL (``build-essential pkg-config
libxkbcommon-dev libwayland-dev libgl1-mesa-dev`` on Debian and Ubuntu).

Testing the installation
------------------------

The quickest test is to open the example data: start STAMP and choose
File > Open example data > Enterotypes. A plot should appear within a few
seconds.

From the command line, the examples in the source repository can be
analysed directly::

   stamp-cli two-groups \
       --profile examples/EnterotypesArumugam/Enterotypes.profile.spf \
       --metadata examples/EnterotypesArumugam/Enterotypes.metadata.tsv \
       --field Enterotype --group1 "Enterotype 1" --group2 "Enterotype 3"

This prints a table with one row per genus.
