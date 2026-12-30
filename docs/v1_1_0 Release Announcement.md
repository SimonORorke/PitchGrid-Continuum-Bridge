PitchGrid-Continuum Bridge https://github.com/SimonORorke/PitchGrid-Continuum-Bridge version 1.1.0 for Windows and macOS is now available.  What's new:

It is no longer necessary to wait till a new tuning is received or a new Continuum preset is selected before rounding overrides are sent to the instruments. The current preset's rounding parameters will be updated as required when rounding overrides are changed in PCB, provided PCB is connected to the editor, the instrument and PitchGrid. 

Rounding override **Initial** provides an option to turn Initial Rounding off. Rounding override **Initial** now has three options:
- **On** turns Initial Rounding on, so that each note's initial pitch will be rounded to the key's specified  tuning pitch.
- **Off** turns Initial Rounding off.
- **No** leaves the preset's Initial Rounding parameter unchanged. If the current preset's Initial Rounding has already been changed by **On** or **Off**, the change will not be backed out.