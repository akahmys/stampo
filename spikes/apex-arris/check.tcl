# The apex spike's independent check: OpenCASCADE's DRAWEXE reads the STEP files arris
# wrote, a program run, its source never read (AGENTS.md S1). Run from the spike's
# directory, after `apex-arris a`, `b`, `c` (and `d`):
#
#   DRAWEXE -b -f check.tcl
#
# Each file: its validity, its solids, its free boundaries, its volume, and each face's
# area, to set against the exact (REPORT.md), since OpenCASCADE read a face meeting the axis
# at a point, as truck wrote it, short in area (docs/tools/opencascade.md).

pload MODELING DATAEXCHANGE

foreach c {a b c d} {
    if {![file exists target/step/$c.stp]} { continue }
    newmodel
    stepread target/step/$c.stp s *
    puts "$c: [checkshape s_1]"
    puts "$c shape: [string trim [whatis s_1]]"
    freebounds s_1 1.e-4
    puts "$c free boundaries: closed [llength [explode s_1_c]] open [llength [explode s_1_o]]"
    regexp {Mass\s*:\s*(\S+)} [vprops s_1 1.e-9] -> volume
    puts "$c volume: $volume"
    set k 0
    foreach f [explode s_1 F] {
        regexp {Mass\s*:\s*(\S+)} [sprops $f 1.e-9] -> area
        puts "$c face $k: [lindex [whatis $f] 4] area $area"
        incr k
    }
}
puts "done"
exit
