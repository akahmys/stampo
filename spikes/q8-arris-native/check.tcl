# Q8's second spike's independent check, as the first's: OpenCASCADE's DRAWEXE reads the STEP files the spike wrote, a
# program run, its source never read (AGENTS.md S1). Run from the directory the spike ran
# in, with a first line naming the mode:
#
#   (echo 'set mode plate'; cat check.tcl) > c.tcl; DRAWEXE -b -f c.tcl
#
# arris's file: its validity, its free boundaries and its volume, against truck's file's.
# Then, unless the mode is the volute, each face by its name in both files, through their
# labels as stampino-brep reads names (docs/tools/opencascade.md): the largest difference
# of area and of centre between the faces of one name, and names in one file only.

pload MODELING OCAF XDE DATAEXCHANGE
param read.stepcaf.subshapes.name 1

proc faces {file doc} {
    # A shape is a name of the top level, seen in a proc only so (docs/tools/opencascade.md).
    global g
    ReadStep $doc $file
    set out [dict create]
    foreach e [regexp -all -inline -line {^0:1:1(?::[0-9]+)+} [XDumpDF $doc]] {
        if {[catch {XGetShape g $doc $e}] == 0 && [string match "*FACE*" [whatis g]]} {
            set name [GetName $doc $e]
            set p [sprops g 1.e-9]
            regexp {Mass\s*:\s*(\S+)} $p -> area
            regexp {X =\s+(\S+)\s+Y =\s+(\S+)\s+Z =\s+(\S+)} $p -> x y z
            dict set out $name [list $area $x $y $z]
        }
    }
    return $out
}

foreach k {truck arris} {
    stepread target/step/$mode-$k.stp $k *
}
puts "arris: [checkshape arris_1]"
puts "arris solids: [llength [explode arris_1 SO]], truck solids: [llength [explode truck_1 SO]]"
freebounds arris_1 1.e-4
puts "arris free boundaries: closed [llength [explode arris_1_c]] open [llength [explode arris_1_o]]"
foreach k {truck arris} {
    regexp {Mass\s*:\s*(\S+)} [vprops ${k}_1 1.e-9] -> volume
    puts "$k volume: $volume"
}
if {$mode ne "volute"} {
    set t [faces target/step/$mode-truck.stp T]
    set a [faces target/step/$mode-arris.stp A]
    set worst_area 0.0
    set worst_centre 0.0
    set missing {}
    dict for {name v} $t {
        if {![dict exists $a $name]} { lappend missing $name; continue }
        set w [dict get $a $name]
        set da [expr {abs([lindex $v 0] - [lindex $w 0]) / [lindex $v 0]}]
        set dc [expr {sqrt(([lindex $v 1] - [lindex $w 1]) ** 2 + ([lindex $v 2] - [lindex $w 2]) ** 2 + ([lindex $v 3] - [lindex $w 3]) ** 2)}]
        if {$da > $worst_area} { set worst_area $da }
        if {$dc > $worst_centre} { set worst_centre $dc }
    }
    puts "named faces: truck [dict size $t], arris [dict size $a], missing in arris [llength $missing]"
    puts "by name: largest relative area difference $worst_area, largest centre distance $worst_centre"
}
exit
