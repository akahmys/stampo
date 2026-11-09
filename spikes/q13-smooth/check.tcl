# Q13's independent check of arris's fillet and shell: OpenCASCADE's DRAWEXE reads the STEP
# files the spike wrote, a program run, its source never read (AGENTS.md S1). Run from this
# directory, after `q13-smooth brep <dir>`, with a first line naming the directory:
#
#   (echo 'set dir target/step'; cat check.tcl) > target/c.tcl
#   DRAWEXE -b -f target/c.tcl
#
# Shapes are names of the top level, and no proc touches one (docs/tools/opencascade.md).
# For each fillet: arris's result read, its validity and volume; OpenCASCADE's own `blend` of
# the same edges of the solid as built, each edge found as the one nearest the midpoint arris
# gave, its volume, and bcut of the two either way. For each shell: arris's result read, its
# validity and volume; OpenCASCADE's own, `offsetload` by −t with the opened face found the
# same way, or for a closed one the solid less its `offsetload` by −t, each joined sharp
# (`offsetparameter … c i`, as arris joins its skin), its volume, and bcut of the two either
# way. Where arris refused, OpenCASCADE's own is still tried, and a command that makes no
# shape counts as refused (`isdraw`).

pload MODELING DATAEXCHANGE
source $dir/cases.tcl

proc mass {text} {
    if {[regexp {Mass\s*:\s*(\S+)} $text -> v]} { return $v }
    return none
}
proc valid {text} { return [expr {[string match "*seems to be valid*" $text] ? 1 : 0}] }

foreach f $fillets {
    lassign $f name tag made radius mids
    stepread $dir/$name.stp o *
    explode o_1 E
    set n [llength [directory o_1_*]]
    set args {}
    foreach p $mids {
        lassign $p x y z
        vertex v $x $y $z
        set best {}
        set dist 1e300
        for {set i 1} {$i <= $n} {incr i} {
            distmini d v o_1_$i
            set dv [dval d_val]
            if {$dv < $dist} { set dist $dv; set best o_1_$i }
        }
        lappend args $radius $best
    }
    set occt none
    set ovalid 0
    catch {unset r}
    if {[catch {eval blend r o_1 $args} err] == 0 && [isdraw r]} {
        set occt [mass [vprops r 1.e-9]]
        set ovalid [valid [checkshape r]]
    }
    if {!$made} {
        puts "fillet $tag refused by arris; blend volume $occt valid $ovalid"
        continue
    }
    stepread $dir/$tag-fillet.stp a *
    set ok [valid [checkshape a_1]]
    set mine [mass [vprops a_1 1.e-9]]
    set cuts "none none"
    if {$occt ne "none"} {
        bcut d1 a_1 r
        bcut d2 r a_1
        set cuts "[mass [vprops d1 1.e-9]] [mass [vprops d2 1.e-9]]"
    }
    puts "fillet $tag valid $ok volume $mine blend volume $occt valid $ovalid cuts $cuts"
}

foreach s $shells {
    lassign $s name how made thickness at
    stepread $dir/$name.stp o *
    set occt none
    set ovalid 0
    if {$how eq "open"} {
        explode o_1 F
        set n [llength [directory o_1_*]]
        lassign $at x y z
        vertex v $x $y $z
        set best {}
        set dist 1e300
        for {set i 1} {$i <= $n} {incr i} {
            distmini d v o_1_$i
            set dv [dval d_val]
            if {$dv < $dist} { set dist $dv; set best o_1_$i }
        }
        catch {unset r}
        offsetparameter 1.e-7 c i
        if {[catch {offsetload o_1 -$thickness $best; offsetperform r} err] == 0 && [isdraw r]} {
            set occt [mass [vprops r 1.e-9]]
            set ovalid [valid [checkshape r]]
        }
    } else {
        catch {unset r i}
        offsetparameter 1.e-7 c i
        if {[catch {offsetload o_1 -$thickness; offsetperform i} err] == 0 && [isdraw i]
                && [catch {bcut r o_1 i} err] == 0 && [isdraw r]} {
            set occt [mass [vprops r 1.e-9]]
            set ovalid [valid [checkshape r]]
        }
    }
    if {!$made} {
        puts "shell $name $how refused by arris; offset volume $occt valid $ovalid"
        continue
    }
    stepread $dir/$name-shell-$how.stp a *
    set ok [valid [checkshape a_1]]
    set mine [mass [vprops a_1 1.e-9]]
    set cuts "none none"
    if {$occt ne "none"} {
        bcut d1 a_1 r
        bcut d2 r a_1
        set cuts "[mass [vprops d1 1.e-9]] [mass [vprops d2 1.e-9]]"
    }
    puts "shell $name $how valid $ok volume $mine offset volume $occt valid $ovalid cuts $cuts"
}
