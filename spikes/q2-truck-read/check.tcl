# Q2's reading spike: OpenCASCADE's DRAWEXE reads each file of the corpus, the reference
# truck's reading is compared with. A program run, its source never read (AGENTS.md S1).
# Run from this directory, after gen.tcl:
#
#   DRAWEXE -b -f check.tcl
#
# Writes target/occt.tsv: the file, whether the reader's check finds it valid, its solids
# and faces (a placed instance counted again, `nbshapes -t`), its volume, and its size in
# millimetres, the reader converting the file's unit on reading.

pload ALL

proc count {text kind} {
    if {[regexp "$kind *: *(\[0-9\]+)" $text -> n]} { return $n }
    return ?
}

set out [open target/occt.tsv w]
puts $out "file\tvalid\tsolids\tfaces\tvolume\tdx\tdy\tdz"
foreach file [lsort [glob target/corpus/*.stp]] {
    stepread $file s *
    set valid [expr {[string match "*seems to be valid*" [checkshape s_1]] ? "valid" : "invalid"}]
    set shapes [nbshapes s_1 -t]
    regexp {Mass\s*:\s*(\S+)} [vprops s_1 1.e-9] -> volume
    lassign [bounding s_1 -optimal -noTriangulation] x0 y0 z0 x1 y1 z1
    set row [list [file tail $file] $valid [count $shapes SOLID] [count $shapes FACE] $volume \
        [format %.6f [expr {$x1 - $x0}]] [format %.6f [expr {$y1 - $y0}]] [format %.6f [expr {$z1 - $z0}]]]
    puts $out [join $row \t]
    puts [join $row \t]
}
close $out
