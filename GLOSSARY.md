# tinyasr-mic

A command that turns what a person says into text, offline, for that person or for a program that runs it.

## Language

**Dictation**:
One run of the command, from opening the microphone to printing the text.
_Avoid_: Session, recording

**Caller**:
Whoever starts and stops a **Dictation**: a person at a terminal, or a program such as cicoria.
_Avoid_: Client, host, parent

**Model**:
A downloaded file that recognizes one or more languages.
_Avoid_: Language pack, bundle

**Candidate languages**:
The languages a **Dictation** may be in. With one candidate there is nothing to detect.
_Avoid_: Allowed languages, language list

**Detector**:
What picks the one language of a **Dictation** among its **Candidate languages**.
_Avoid_: Language recognition, language ID

**Setup**:
Getting the **Models** of some languages, with the **Detector**, onto the machine. Only setup uses the network.
_Avoid_: Install, which is getting the command itself
