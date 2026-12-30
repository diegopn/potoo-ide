# Windows installer exit codes

Potoo IDE uses the Inno Setup exit codes below. A nonzero code means the installation did not complete.

| Code | Meaning |
| --- | --- |
| 0 | Setup completed successfully. |
| 1 | Setup failed to initialize. |
| 2 | Installation was canceled before it started. |
| 3 | Setup failed while preparing the next installation phase. |
| 4 | A fatal error occurred during installation. |
| 5 | Installation was canceled or aborted. |
| 6 | The debugger terminated Setup. |
| 7 | Setup could not proceed with installation. |
| 8 | Setup could not proceed and Windows must be restarted. |

See the [Inno Setup documentation](https://jrsoftware.org/inno-setup/documentation/topic_setupexitcodes.htm) for details and additional codes.
