Shack Suite: the Shack Server on its own
========================================

This is the Shack Server without the Logbook window, for a computer that runs the server by
itself. Most people want the "ShackSuite" installer instead, which has both and starts the
server for you.

Running it
----------

Windows:   double-click shack-server.exe, or run it from a terminal.
Linux:     ./shack-server   (on a Raspberry Pi, use the linux-arm64 download)
macOS:     ./shack-server   (the first time, right-click it and choose Open)

It prints where its database is and the address it listens on, then keeps running until you
press Ctrl+C. The Logbook finds it at http://127.0.0.1:8731.

Important: for now the server only accepts connections from the same computer. Using it from
another computer on the network comes with a later version, together with passwords to keep
it safe.

Where your data is
------------------

shack.db (your log and settings) and machine.key (which unlocks stored passwords) are in:

  Windows   %APPDATA%\ShackSuite\data
  Linux     ~/.local/share/shacksuite
  macOS     ~/Library/Application Support/ShackSuite

Back up both files with the server stopped.

Settings
--------

Environment variables, set before starting it:

  SHACK_SERVER_PORT   the port to listen on (default 8731)
  SHACK_DB_PATH       where the database file is (default: the folder above)

Radio control
-------------

Rig control uses Hamlib's rigctld, which is not included: install Hamlib (https://hamlib.github.io)
if you want the server to control a radio.

Licence
-------

GNU General Public License, version 3 only. See LICENSE.
