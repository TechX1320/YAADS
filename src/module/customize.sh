[ "$BOOTMODE" = true ] || abort "Use the Magisk app on the original device."
@BIND@
[ "$(yaads_identity)" = "@HASH@" ] || abort "Different device, kernel or ROM. Generate a new module."
ui_print "YAADS | policy@ID@ @MAX@ -> @NEW@ kHz, @MODE@"
ui_print "Disable and reboot to undo. Check status in YAADS Root."
