# Q2's reading spike: the corpus, STEP files written by OpenCASCADE's DRAWEXE, a program
# run, its source never read (AGENTS.md S1). Run from this directory:
#
#   DRAWEXE -b -f gen.tcl
#
# Each file is one model (a session's writes otherwise accumulate), into target/corpus/.
# The shapes cover the surfaces STEP's B-reps use, the topology a reader meets (holes,
# several solids, an assembly placed by transforms), three schemas, three units, and names
# on faces.

pload ALL
file mkdir target/corpus

# A DRAW shape is not seen inside a proc unless named global there.
proc write {shape name} {
    global $shape
    newmodel
    stepwrite a $shape target/corpus/$name.stp
}

# Surfaces, one solid each.
box box 10 20 30
write box box
explode box e
blend box_fillet box 2 box_1
write box_fillet box_fillet
pcylinder cylinder 5 20
write cylinder cylinder
pcone cone 5 2 10
write cone cone
psphere sphere 4
write sphere sphere
ptorus torus 10 2
write torus torus
circle c1 0 0 0 5
circle c2 0 0 10 3
circle c3 0 0 20 4
foreach i {1 2 3} { mkedge e$i c$i; wire w$i e$i }
thrusections loft 1 0 w1 w2 w3
write loft loft

# Topology: a hole, two solids apart, a fillet on a cut.
box plate 0 0 0 40 30 5
pcylinder pin 4 20
ttranslate pin 20 15 -5
bcut holed plate pin
write holed holed
box second 50 0 0 10 10 10
compound box second two_solids
write two_solids two_solids

# An assembly: the same box placed twice by transforms.
XNewDoc A
box part 5 5 5
copy part moved
ttranslate moved 10 0 0
compound part moved placed
XAddShape A placed 1
WriteStep A target/corpus/assembly.stp

# Schemas.
foreach schema {AP203 AP242DIS} {
    param write.step.schema $schema
    write box_fillet box_fillet_[string tolower $schema]
}
param write.step.schema AP214IS

# Names on faces.
box named 10 20 30
XNewDoc N
set top [XAddShape N named]
explode named f
for {set i 1} {$i <= 6} {incr i} {
    SetName N [XAddSubShape N named_$i $top] "face [expr {$i - 1}]"
}
param write.stepcaf.subshapes.name 1
WriteStep N target/corpus/named.stp
param write.stepcaf.subshapes.name 0

# Units: the same 1 × 2 × 3 mm box, written in inches and in metres.
box small 1 2 3
foreach unit {INCH M} {
    param write.step.unit $unit
    write small small_[string tolower $unit]
}
param write.step.unit MM
write small small_mm
