# 3D geometry

Builds a model with a movable cross section

## Trigger

A solid or cross section matters

## Input

Solid, dimensional bounds, units and frame budget

## Instruction

Choose an allowed solid, camera, base and slice. Link radius and height controls. Support rotation, reset, side view and a flat alternative with numerical values.

## Output

scene_3d

## Example

Compare a cone and cylinder with equal dimensions. Halfway up the cone the radius is r/2.

## Check

Check positive dimensions and the 1:3 volume ratio. Verify end caps, clipping, keyboard access and idle rendering.

## Sample output

With r = 2 and h = 3, the cylinder holds 12π and the cone holds 4π cubic units. Halfway up the cone the radius is 1.
