# Q11's independent check of arris: OpenCASCADE's DRAWEXE reads the STEP files the spike
# wrote, a program run, its source never read (AGENTS.md S1). Run from this directory, after
# `q11-arris-common <dir>`, with a first line naming the directory:
#
#   (echo 'set dir target/step'; cat check.tcl) > target/c.tcl
#   DRAWEXE -b -f target/c.tcl
#
# Shapes are names of the top level, and no proc touches one (docs/tools/opencascade.md).
# For each placement: arris's moved solid read, its validity, free boundaries and volume; the
# solid as built, moved by OpenCASCADE's own command, and bcut of the two either way. For
# each intersection: arris's result read, its validity, free boundaries and volume;
# OpenCASCADE's own bcommon of the operands read, its volume, and bcut of the two either way.
# A line `base` first: a file read twice and bcut either way, the comparison's own error.

pload MODELING DATAEXCHANGE
source $dir/cases.tcl

proc mass {text} {
    if {[regexp {Mass\s*:\s*(\S+)} $text -> v]} { return $v }
    return none
}
proc count {text kind} {
    if {[regexp "$kind *: *(\[0-9\]+)" $text -> n]} { return $n }
    return 0
}
proc valid {text} { return [expr {[string match "*seems to be valid*" $text] ? 1 : 0}] }

foreach solid {cylinder blade scroll} {
    if {![file exists $dir/$solid.stp]} { continue }
    stepread $dir/$solid.stp o *
    stepread $dir/$solid.stp p *
    bcut d1 o_1 p_1
    bcut d2 p_1 o_1
    puts "base $solid volume [mass [vprops o_1 1.e-9]] cuts [mass [vprops d1 1.e-9]] [mass [vprops d2 1.e-9]]"
}

foreach move $moves {
    lassign $move solid motion command tag
    stepread $dir/$solid.stp o *
    stepread $dir/$solid-$motion.stp a *
    set ok [valid [checkshape a_1]]
    freebounds a_1 1.e-4
    set free [expr {[count [nbshapes a_1_c] WIRE] + [count [nbshapes a_1_o] WIRE]}]
    copy o_1 m
    eval $command
    bcut d1 a_1 m
    bcut d2 m a_1
    puts "move $solid $motion $tag valid $ok free $free volume [mass [vprops o_1 1.e-9]] moved [mass [vprops a_1 1.e-9]] cuts [mass [vprops d1 1.e-9]] [mass [vprops d2 1.e-9]]"
}

foreach c $commons {
    lassign $c name exact made
    stepread $dir/$name-a.stp a *
    stepread $dir/$name-b.stp b *
    bcommon k a_1 b_1
    set occt [mass [vprops k 1.e-9]]
    set solids [count [nbshapes k] SOLID]
    if {!$made} {
        puts "common $name refused by arris; bcommon volume $occt solids $solids"
        continue
    }
    stepread $dir/$name-r.stp r *
    set ok [valid [checkshape r_1]]
    freebounds r_1 1.e-4
    set free [expr {[count [nbshapes r_1_c] WIRE] + [count [nbshapes r_1_o] WIRE]}]
    set arris [mass [vprops r_1 1.e-9]]
    bcut d1 r_1 k
    bcut d2 k r_1
    puts "common $name valid $ok free $free volume $arris bcommon $occt solids $solids exact $exact cuts [mass [vprops d1 1.e-9]] [mass [vprops d2 1.e-9]]"
}
exit
