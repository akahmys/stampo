# Q2's independent reader: OpenCASCADE's DRAWEXE reads each STEP file the spike wrote, a
# program run, its source never read (AGENTS.md S1). Run from this directory, after
# `cargo run --release`:
#
#   DRAWEXE -b -f check.tcl
#
# One line a file: its validity check, the faces, shells and solids the reader made, the
# wires of free edges, the volume, and the reader's warnings. The reader repairs what it
# reads (its FixShape, which also makes the edges' curves on their surfaces, which truck
# does not write), so a fault it corrects shows as a warning, not as an invalid shape.
# Then the faces' names, read into a document.

pload ALL

proc count {text kind} {
    if {[regexp "$kind *: *(\[0-9\]+)" $text -> n]} { return $n }
    return ?
}

# The wires in what nbshapes printed of a shape freebounds made: it leaves a null shape,
# which nbshapes reports as nothing, where there are none. (nbshapes called inside a proc
# found no shape of the name, so it is called at the top level.)
proc wires {text} {
    if {[string trim $text] eq ""} { return 0 }
    return [count $text WIRE]
}

foreach file [lsort [glob target/step/*.stp]] {
    stepread $file s *
    set warnings {}
    foreach line [split [tpstat c] "\n"] {
        if {[regexp {^\s*[0-9]+\s+(W:.*)$} $line -> w]} { lappend warnings [string trim $w] }
    }
    set valid [expr {[string match "*seems to be valid*" [checkshape s_1]] ? "valid" : "INVALID"}]
    set shapes [nbshapes s_1]
    freebounds s_1 0
    set free [expr {[wires [nbshapes s_1_c]] + [wires [nbshapes s_1_o]]}]
    regexp {Mass\s*:\s*(\S+)} [vprops s_1 1.e-9] -> volume
    puts [format "%-26s %s, faces %s, shells %s, solids %s, free wires %s, volume %s, warnings %s" \
        [file tail $file] $valid [count $shapes FACE] [count $shapes SHELL] [count $shapes SOLID] \
        $free $volume [expr {[llength $warnings] ? $warnings : "none"}]]
}

param read.stepcaf.subshapes.name 1
set k 0
foreach file [lsort [glob target/step/*-named.stp]] {
    set D doc[incr k]
    ReadStep $D $file
    set names [lsort -unique [regexp -all -inline {"face [0-9]+"} [XDumpDF $D]]]
    set areas {}
    foreach j {1 2 3} {
        XGetShape f $D 0:1:1:1:$j
        regexp {Mass\s*:\s*(\S+)} [sprops f 1.e-9] -> area
        lappend areas $area
    }
    puts [format "%-26s distinct face names %d, areas of the faces at 0:1:1:1:1-3: %s" \
        [file tail $file] [llength $names] $areas]
}
