# Q7's independent check: OpenCASCADE's DRAWEXE reads the STEP files the spike wrote, a
# program run, its source never read (AGENTS.md S1). Run from this directory, after
# `q7-truck-boolean control 3 46 0.05 control`:
#
#   DRAWEXE -b -f check.tcl
#
# The difference truck-shapeops made, read: its validity and volume. The same difference
# made by OpenCASCADE's own Boolean, bcut, of the operands read: its validity and volume.
# Shapes are names of the top level (docs/tools/opencascade.md).

pload ALL

stepread target/step/control-volute.stp v *
stepread target/step/control-outer.stp a *
stepread target/step/control-room.stp b *
puts "truck-shapeops: [checkshape v_1]"
regexp {Mass\s*:\s*(\S+)} [vprops v_1 1.e-9] -> volume
puts "truck-shapeops volume: $volume"
bcut c a_1 b_1
puts "bcut: [checkshape c]"
regexp {Mass\s*:\s*(\S+)} [vprops c 1.e-9] -> volume
puts "bcut volume: $volume"
exit
