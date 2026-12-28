; Up to 0.1.1 the publisher was named differently, and the installer keeps a note of its own under that name.
!macro NSIS_HOOK_POSTINSTALL
  DeleteRegKey HKCU "Software\Prism SEM contributors\Prism SEM"
  DeleteRegKey /ifempty HKCU "Software\Prism SEM contributors"
!macroend
