# Q7's independent check of arris: OpenCASCADE's DRAWEXE reads the STEP files the spike
# wrote, a program run, its source never read (AGENTS.md S1). Run from this directory, after
# `q7-arris <mode>`, with a first line naming the mode and the tools:
#
#   (echo 'set mode volute; set tools {t0 t1}'; cat check.tcl) > target/c.tcl
#   DRAWEXE -b -f target/c.tcl
#
# The difference arris made, read: its validity, its free boundaries and its volume. The same
# differences made by OpenCASCADE's own Boolean, bcut, of the operands read: its validity
# and volume. Shapes are names of the top level (docs/tools/opencascade.md).

pload MODELING DATAEXCHANGE

stepread target/step/$mode-result.stp r *
puts "arris: [checkshape r_1]"
freebounds r_1 1.e-4
puts "arris free boundaries: closed [llength [explode r_1_c]] open [llength [explode r_1_o]]"
regexp {Mass\s*:\s*(\S+)} [vprops r_1 1.e-9] -> volume
puts "arris volume: $volume"
stepread target/step/$mode-a.stp a *
copy a_1 c
foreach t $tools {
    # The box is arris's own, made here as its corners say.
    if {$t eq "box"} {
        box box_1 -70 -5 0 30 10 20
    } else {
        stepread target/step/$mode-$t.stp $t *
    }
    bcut c c ${t}_1
}
puts "bcut: [checkshape c]"
regexp {Mass\s*:\s*(\S+)} [vprops c 1.e-9] -> volume
puts "bcut volume: $volume"
exit
