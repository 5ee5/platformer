#!/usr/bin/env python3
"""Builds assets/levels/world.ldtk (LDtk 1.5.3 format) from the level functions below.

This is how the 30 shipped levels were made. LDtk is the real editor for levels, so
only use this if you'd rather keep designing levels in code.

WARNING: it rewrites the whole file. Anything changed in LDtk since the last run would
be lost, so the script refuses to overwrite a file that differs from what it would
write, unless you pass --force (do that only after checking the difference is just
the change you made here).

Each level is a function that builds a Grid (tile cells, inclusive ranges):
  solid / empty / spikes / lava   fill tiles ('#', '.', '^', '~')
  put(ch, x, y)                   place an object in an empty cell: 'P' player start,
                                  'E' enemy, 'S' spiky enemy, 'X' exit, 'C' checkpoint
                                  (all standing on the floor of that cell)
  replace(old, new, x, y)         swap one object for another (e.g. 'E' for 'S')
  flyer(x, y, ex, ey)             a flyer gliding between two cell centers
  coins((x, y), ...)              coins at cell centers
  platform(x, y, tiles, ex, ey)   a moving platform `tiles` wide whose top-left cell
                                  travels from (x, y) to (ex, ey)
Levels play in the order of LEVELS at the bottom.

Usage (from the repo root):
  python3 tools/gen_world.py assets/levels/world.ldtk           # writes if unchanged
  python3 tools/gen_world.py assets/levels/world.ldtk --force   # overwrite anyway
It prints every level as ASCII with rulers. Then run `cargo test`: it checks that
every level can be finished with every coin, among other things.
"""
import json
import random
import sys
import uuid

G = 16
random.seed(7)


def iid():
    return str(uuid.UUID(int=random.getrandbits(128), version=4))


class Grid:
    """A level being built: border walls, then fill operations. Coordinates are tile
    cells, ranges are inclusive."""

    def __init__(self, w, h):
        self.w, self.h = w, h
        self.cells = [["." for _ in range(w)] for _ in range(h)]
        self.solid(0, 0, w - 1, 0)
        self.solid(0, 0, 0, h - 1)
        self.solid(w - 1, 0, w - 1, h - 1)
        self.platforms = []
        self.flyers = []

    def fill(self, ch, x0, y0, x1, y1):
        for y in range(y0, y1 + 1):
            for x in range(x0, x1 + 1):
                self.cells[y][x] = ch
        return self

    def solid(self, x0, y0, x1, y1):
        return self.fill("#", x0, y0, x1, y1)

    def empty(self, x0, y0, x1, y1):
        return self.fill(".", x0, y0, x1, y1)

    def spikes(self, x0, x1, y):
        return self.fill("^", x0, y, x1, y)

    def lava(self, x0, y0, x1, y1):
        return self.fill("~", x0, y0, x1, y1)

    def put(self, ch, x, y):
        assert self.cells[y][x] == ".", f"cell {x},{y} is {self.cells[y][x]!r}, not empty"
        self.cells[y][x] = ch
        return self

    def coins(self, *cells):
        for x, y in cells:
            self.put("o", x, y)
        return self

    def platform(self, x, y, tiles, end_x, end_y):
        self.platforms.append((x, y, tiles, end_x, end_y))
        return self

    def flyer(self, x, y, end_x, end_y):
        """A flyer gliding between the centers of cells (x, y) and (end_x, end_y)."""
        self.flyers.append((x, y, end_x, end_y))
        return self

    def replace(self, old, new, x, y):
        """Swap one object for another, e.g. a walker ('E') for a spiky ('S')."""
        assert self.cells[y][x] == old, f"cell {x},{y} is {self.cells[y][x]!r}, not {old!r}"
        self.cells[y][x] = new
        return self

    def spec(self, name):
        return dict(name=name, rows=["".join(r) for r in self.cells], platforms=self.platforms, flyers=self.flyers)


def first_steps():
    g = Grid(44, 12).solid(0, 10, 43, 11)
    g.put("P", 2, 9)
    g.solid(8, 9, 9, 9)                          # a small step to hop
    g.coins((8, 8), (9, 8))
    g.empty(13, 10, 15, 11)                      # 3-wide pit
    g.coins((13, 7), (14, 6), (15, 7))
    g.solid(19, 8, 26, 9)                        # plateau with an enemy to stomp
    g.put("E", 23, 7)
    g.coins((20, 7), (26, 6))
    g.empty(30, 10, 33, 11)                      # 4-wide pit: needs a running jump
    g.coins((31, 8), (32, 8))
    g.coins((37, 9))
    g.put("X", 40, 9)
    return g.spec("First_steps")


RUINS_BASE = [
    "################################################################",
    "#..............................................................#",
    "#..............................................................#",
    "#..............................................................#",
    "#..............................................................#",
    "#..............................................................#",
    "#..............................................................#",
    "#..............................................................#",
    "#.................................###..........................#",
    "#...................................#..........................#",
    "#...................................#.................#####....#",
    "#............................#.##...#...##########.............#",
    "#.......................#....#......#...##########.............#",
    "#.......................#....#......#..........................#",
    "##########..####....############################################",
    "##########..####....############################################",
]


def ruins():
    # The original test level, now with coins, a checkpoint and an exit.
    g = Grid(64, 16)
    g.cells = [list(r) for r in RUINS_BASE]
    g.put("P", 3, 13)
    # (The original's fifth enemy, on the floor at the end, is gone: it patrolled
    # through the low corridor, where it can't be stomped.)
    for x, y in [(13, 13), (26, 13), (44, 10), (56, 9)]:
        g.put("E", x, y)
    g.coins((10, 11), (11, 11), (17, 10), (18, 10))     # over the two gaps
    g.coins((29, 10), (31, 10))                          # thin wall and stair step
    g.coins((34, 7), (35, 6), (36, 7))                   # top of the tall wall
    g.coins((42, 13), (44, 13), (46, 13))                # inside the low corridor
    g.coins((42, 10), (47, 10))                          # on top of the slab
    g.coins((55, 9), (57, 9))                            # floating platform
    g.put("C", 38, 13)
    g.put("X", 61, 13)
    return g.spec("Ruins")


def spike_garden():
    g = Grid(56, 14).solid(0, 12, 55, 13)
    g.put("P", 2, 11)
    g.spikes(7, 9, 12)                           # spike pit set into the floor
    g.coins((7, 9), (8, 8), (9, 9))
    g.solid(12, 10, 14, 11)                      # launch block...
    g.spikes(15, 18, 11)                         # ...over a strip of floor spikes
    g.coins((16, 8), (17, 8))
    g.put("E", 22, 11)
    g.solid(27, 9, 27, 11)                       # wall that keeps the enemy in
    g.put("C", 29, 11)
    g.solid(32, 7, 41, 7)                        # slab with spikes hanging under it:
    g.spikes(32, 41, 8)                          # walk under, don't jump
    g.coins((34, 11), (37, 11), (40, 11))
    g.spikes(43, 46, 12)                         # wide spike pit
    g.coins((44, 9), (45, 9))
    g.solid(48, 8, 50, 8)                        # ledge above the pit's far side
    g.coins((48, 7), (50, 7))
    g.put("E", 51, 11)
    g.put("X", 53, 11)
    return g.spec("Spike_garden")


def moving_on():
    g = Grid(64, 16)
    g.solid(0, 12, 8, 15)                        # start ledge
    g.put("P", 2, 11)
    g.solid(1, 15, 62, 15)
    g.spikes(9, 62, 14)                          # a chasm floored with spikes
    g.platform(9, 12, 3, 18, 12)                 # ferry across
    g.coins((12, 11), (16, 11))
    g.solid(22, 11, 25, 14)                      # first island
    g.coins((23, 10))
    g.platform(26, 10, 3, 36, 10)                # second ferry, a step higher
    g.coins((29, 9), (33, 9))
    g.solid(40, 10, 44, 14)                      # checkpoint island
    g.put("C", 42, 9)
    g.platform(46, 10, 3, 46, 4)                 # elevator up
    g.coins((47, 7))
    g.solid(50, 5, 62, 5)                        # exit ledge
    g.coins((53, 4), (55, 4))
    g.put("E", 57, 4)
    g.put("X", 60, 4)
    return g.spec("Moving_on")


def the_climb():
    g = Grid(24, 36).solid(0, 35, 23, 35)
    g.put("P", 2, 34)
    g.coins((4, 34))
    g.solid(6, 32, 10, 32)                       # L1
    g.coins((8, 31))
    g.solid(13, 29, 17, 29)                      # L2, with an enemy
    g.put("E", 15, 28)
    g.solid(18, 26, 22, 26)                      # L3
    g.coins((20, 25), (21, 25))
    g.solid(11, 23, 15, 23)                      # L4
    g.spikes(13, 13, 22)                         # a spike to hop in the middle of L4
    g.coins((12, 22))
    g.solid(4, 20, 8, 20)                        # L5 with the checkpoint
    g.put("C", 6, 19)
    g.platform(10, 19, 3, 10, 10)                # elevator
    g.coins((11, 15))
    g.solid(14, 10, 19, 10)                      # L6, a spike to hop
    g.spikes(16, 16, 9)
    g.coins((18, 9))
    g.solid(20, 7, 22, 7)                        # L7
    g.solid(13, 4, 18, 4)                        # L8: the top, with the exit
    g.coins((14, 3))
    g.put("X", 16, 3)
    return g.spec("The_climb")


def spike_bridges():
    # Stepping-stone pillars over a floor of spikes, at varying heights.
    g = Grid(60, 14).solid(0, 13, 59, 13)
    g.spikes(1, 58, 12)
    g.solid(1, 10, 5, 12)                        # start
    g.put("P", 2, 9)
    pillars = [(9, 10, 10), (14, 16, 9), (20, 24, 9), (28, 29, 7), (33, 37, 9), (41, 42, 10), (46, 47, 8)]
    for x0, x1, top in pillars:
        g.solid(x0, top, x1, 12)
    g.solid(51, 10, 58, 12)                      # finish
    g.put("E", 22, 8)
    g.put("C", 35, 8)
    g.coins((7, 7), (12, 6), (18, 6), (26, 4), (31, 5), (39, 7), (44, 6), (49, 6))
    g.put("E", 54, 9)
    g.put("X", 57, 9)
    return g.spec("Spike_bridges")


def platform_hop():
    # A chain of moving platforms over spikes: across, up, across, down, up. There's
    # always something solid to wait on between two platforms, because they all move in
    # step and two of them may never line up with each other.
    g = Grid(72, 16)
    g.solid(1, 15, 70, 15)
    g.spikes(1, 70, 14)
    g.solid(1, 12, 5, 14)                        # start ledge
    g.put("P", 2, 11)
    g.platform(6, 12, 3, 13, 12)
    g.coins((10, 11))
    g.solid(16, 12, 18, 14)                      # rest stop
    g.platform(19, 12, 3, 19, 6)                 # elevator
    g.coins((20, 9))
    # A one-tile gap after a rising elevator's top stop: a ledge flush with it would be
    # in the way of anyone standing at the elevator's front edge on the way up.
    g.solid(23, 6, 26, 6)                        # resting ledge
    g.coins((23, 5), (24, 5))
    g.platform(27, 6, 3, 36, 6)
    g.coins((32, 5))
    g.solid(39, 8, 41, 14)                       # rest stop, a step down
    g.platform(42, 10, 3, 48, 10)
    g.coins((45, 9))
    g.solid(51, 10, 54, 14)                      # checkpoint island
    g.put("C", 52, 9)
    g.platform(56, 10, 3, 56, 4)                 # elevator to the top
    g.coins((57, 7))
    g.solid(60, 4, 63, 4)
    g.coins((65, 2))
    g.solid(67, 4, 70, 4)                        # exit ledge
    g.put("X", 69, 3)
    return g.spec("Platform_hop")

def cavern():
    # Three floors connected by drops: a low-ceilinged top floor, a middle floor with a
    # spike pit, and the cave bottom with spikes hanging from above.
    g = Grid(64, 22).solid(0, 21, 63, 21)
    # Top floor.
    g.solid(1, 6, 40, 6)
    g.put("P", 2, 5)
    g.solid(10, 1, 30, 2)                        # low ceiling...
    g.spikes(14, 18, 3)                          # ...with spikes hanging from it
    g.coins((6, 5), (16, 5), (22, 4))
    g.put("E", 26, 5)
    g.solid(8, 5, 8, 5)                          # a step that turns the enemy back
    g.coins((42, 8))                             # falling down the hole
    # Middle floor.
    g.solid(20, 12, 62, 12)
    g.spikes(30, 32, 12)                         # a pit in the middle floor
    g.coins((31, 9))
    g.put("C", 45, 11)
    g.coins((55, 11), (58, 11), (60, 11))
    g.coins((18, 15))                            # dropping to the bottom
    # Bottom.
    g.spikes(35, 40, 13)                         # hanging under the middle floor
    g.spikes(26, 28, 20)
    g.coins((27, 17))
    g.spikes(44, 47, 20)
    g.coins((45, 17), (46, 17))
    g.put("E", 52, 20)
    g.coins((5, 20), (8, 20))                    # a detour to the left end
    g.put("X", 60, 20)
    return g.spec("Cavern")


def tower():
    # A taller climb: zig-zag ledges, then two elevators to the top.
    g = Grid(26, 44).solid(0, 43, 25, 43)
    g.put("P", 2, 42)
    ledges = [(6, 9, 40), (11, 14, 37), (16, 19, 34), (21, 24, 31), (15, 18, 28), (9, 12, 25)]
    for x0, x1, row in ledges:
        g.solid(x0, row, x1, row)
    g.coins((7, 39), (12, 36), (17, 33), (23, 30), (16, 27), (10, 24))
    g.put("E", 18, 33)
    g.put("C", 17, 27)
    g.platform(4, 25, 3, 4, 14)                  # elevator 1
    g.coins((5, 19))
    g.solid(9, 14, 14, 14)
    g.spikes(12, 12, 13)
    g.coins((10, 13), (14, 13))
    g.solid(17, 11, 20, 11)
    g.coins((18, 10))
    g.platform(22, 11, 3, 22, 4)                 # elevator 2
    g.solid(12, 4, 19, 4)                        # the top
    g.put("E", 17, 3)
    g.coins((13, 3))
    g.put("X", 14, 3)
    return g.spec("Tower")


def finale():
    # Everything at once: spike pits and enemies, platforms under hanging spikes (keep
    # your jumps small), then a climb to the exit.
    g = Grid(96, 18).solid(0, 17, 95, 17)
    g.solid(1, 14, 95, 16)
    g.put("P", 2, 13)
    # Part 1: pits and enemies.
    g.spikes(8, 10, 14)
    g.coins((9, 11))
    g.put("E", 15, 13)
    g.solid(19, 12, 21, 13)
    g.spikes(22, 25, 14)
    g.coins((23, 10), (24, 10))
    g.put("E", 29, 13)
    g.put("C", 33, 13)
    # Part 2: a spike chasm crossed on platforms, with spikes hanging above.
    g.empty(36, 14, 63, 16)
    g.spikes(36, 63, 16)
    g.solid(36, 8, 63, 8)
    g.spikes(36, 63, 9)
    g.platform(36, 14, 3, 45, 14)
    g.coins((40, 13))
    g.solid(49, 14, 50, 16)                      # a pillar to rest on
    g.platform(51, 14, 3, 60, 14)
    g.coins((55, 13))
    g.put("C", 66, 13)
    # Part 3: up to the exit.
    g.solid(70, 11, 73, 13)
    g.solid(76, 8, 79, 8)
    g.coins((77, 7))
    g.put("E", 84, 13)
    g.platform(81, 13, 3, 81, 5)
    g.solid(86, 5, 94, 5)
    g.coins((88, 4), (90, 4))
    g.put("X", 92, 4)
    return g.spec("Finale")


def stairway():
    # Floating steps up to a peak (with spikes hanging over it) and back down.
    g = Grid(52, 20).solid(0, 19, 51, 19)
    g.spikes(6, 44, 18)
    g.solid(1, 16, 5, 18)
    g.put("P", 2, 15)
    steps = [(8, 10, 14), (13, 15, 12), (18, 20, 10), (23, 26, 8), (29, 31, 10), (34, 36, 12), (39, 41, 14)]
    for x0, x1, row in steps:
        g.solid(x0, row, x1, row)
    g.solid(22, 3, 27, 3)
    g.spikes(22, 27, 4)                          # over the peak: no big jumps up there
    g.put("C", 25, 7)
    g.coins((7, 12), (12, 10), (17, 8), (22, 6), (28, 7), (33, 9), (38, 11), (43, 13))
    g.solid(45, 16, 50, 18)
    g.put("X", 48, 15)
    g.flyer(21, 12, 21, 6)                       # a flyer guarding the gap below the peak
    return g.spec("Stairway")


def enemy_alley():
    # Enemies fenced into pens by low walls, with spike pits between some pens.
    g = Grid(72, 14).solid(0, 12, 71, 13)
    g.put("P", 2, 11)
    for x in (10, 30, 50):
        g.solid(x, 11, x, 11)                    # low fences
    for x0, x1 in ((19, 21), (39, 41), (59, 61)):
        g.spikes(x0, x1, 12)                     # pits
    g.put("E", 14, 11)
    g.put("E", 25, 11)
    g.put("E", 27, 11)
    g.put("C", 35, 11)
    g.put("E", 45, 11)
    g.put("E", 55, 11)
    g.put("E", 65, 11)
    g.coins((10, 9), (20, 8), (30, 9), (40, 8), (50, 9), (60, 8))
    g.coins((16, 11), (46, 11))
    g.solid(68, 11, 68, 11)
    g.put("X", 69, 11)
    g.replace("E", "S", 27, 11)                  # one of the pair is a spiky
    return g.spec("Enemy_alley")


def elevator_shaft():
    # Four elevators stacked up a shaft, with ledges between them.
    g = Grid(30, 42).solid(0, 41, 29, 41)
    g.put("P", 2, 40)
    g.platform(5, 39, 3, 5, 30)
    g.coins((6, 35))
    g.solid(9, 30, 14, 30)
    g.put("C", 11, 29)
    g.coins((13, 29))
    g.platform(16, 30, 3, 16, 20)
    g.coins((17, 25))
    g.solid(20, 20, 25, 20)
    g.spikes(22, 22, 19)
    g.coins((21, 19), (24, 19))
    g.platform(26, 20, 3, 26, 10)
    g.coins((26, 14))
    g.solid(18, 10, 24, 10)
    g.put("E", 21, 9)
    g.platform(14, 10, 3, 14, 4)
    g.solid(3, 4, 12, 4)
    g.coins((9, 3), (11, 3))
    g.put("X", 5, 3)
    return g.spec("Elevator_shaft")


def descent():
    # The way is down: drop through gaps that alternate sides, floor by floor.
    g = Grid(40, 34).solid(0, 29, 39, 33)
    g.solid(1, 5, 33, 5)
    g.put("P", 2, 4)
    g.coins((12, 4), (24, 4), (36, 8))
    g.solid(6, 11, 38, 11)
    g.spikes(20, 22, 10)
    g.coins((21, 7), (10, 10))
    g.coins((3, 14))
    g.solid(1, 17, 33, 17)
    g.put("E", 15, 16)
    g.put("C", 30, 16)
    g.coins((22, 16), (36, 20))
    g.solid(6, 23, 38, 23)
    g.spikes(18, 20, 23)
    g.coins((19, 20), (30, 22), (3, 26))
    g.spikes(14, 16, 28)
    g.put("E", 25, 28)
    g.coins((15, 25), (32, 28))
    g.put("X", 36, 28)
    g.put("S", 20, 28)                           # a spiky on the bottom floor
    return g.spec("Descent")


def ferry_line():
    # A long line of ferries over spikes, with a pillar to wait on at every stop: one
    # ferry runs under hanging spikes, one is an elevator, one travels diagonally.
    g = Grid(96, 16).solid(0, 15, 95, 15)
    g.spikes(1, 94, 14)
    g.solid(1, 12, 4, 14)
    g.put("P", 2, 11)
    g.platform(5, 12, 3, 12, 12)
    g.coins((9, 11))
    g.solid(15, 11, 16, 14)                      # stop
    g.platform(17, 10, 3, 25, 10)
    g.coins((21, 9))
    g.solid(28, 9, 30, 14)                       # stop, with the checkpoint
    g.put("C", 29, 8)
    g.platform(31, 9, 3, 39, 9)
    g.coins((35, 8))
    g.solid(42, 12, 43, 14)                      # stop
    g.platform(44, 12, 3, 51, 12)                # under the hanging spikes: stay low
    g.solid(44, 7, 53, 7)
    g.spikes(44, 53, 8)
    g.coins((47, 11), (50, 11))
    g.solid(54, 12, 55, 14)                      # stop
    g.platform(56, 12, 3, 56, 5)                 # elevator
    g.coins((57, 9))
    g.solid(60, 5, 63, 5)                        # a tile clear of the elevator (see platform_hop)
    g.coins((60, 4), (61, 4))
    g.platform(64, 5, 3, 72, 8)                  # diagonal
    g.coins((68, 5))
    g.solid(75, 8, 76, 14)                       # stop
    g.platform(77, 8, 3, 84, 8)
    g.coins((80, 7))
    g.solid(87, 8, 94, 8)
    g.put("X", 92, 7)
    return g.spec("Ferry_line")

def needle_eye():
    # Tight tunnels: one only 2 tiles high, one with a spike to hop, one with spikes
    # hanging just over your head.
    g = Grid(64, 14).solid(0, 12, 63, 13)
    g.put("P", 2, 11)
    g.solid(6, 1, 17, 9)                         # tunnel A: 2 high
    g.coins((9, 11), (12, 11), (15, 11))
    g.spikes(20, 22, 12)
    g.coins((21, 8))
    g.solid(26, 1, 37, 8)                        # tunnel B: 3 high, a spike to hop
    g.spikes(31, 31, 11)
    g.coins((29, 11), (34, 11))
    g.put("C", 40, 11)
    g.solid(46, 1, 57, 8)                        # tunnel C: spikes hanging inside
    g.spikes(48, 55, 9)
    g.coins((50, 11), (53, 11))
    g.put("X", 60, 11)
    return g.spec("Needle_eye")


def sky_islands():
    # Long jumps between floating islands, with an elevator and a ferry.
    g = Grid(84, 24).solid(0, 23, 83, 23)
    g.spikes(1, 82, 22)
    g.solid(1, 18, 6, 21)
    g.put("P", 2, 17)
    islands = [(10, 13, 16), (17, 19, 14), (23, 27, 14), (31, 33, 11), (37, 41, 13), (47, 50, 6), (55, 57, 8), (61, 64, 10)]
    for x0, x1, top in islands:
        g.solid(x0, top, x1, 21)
    g.put("E", 25, 13)
    g.put("C", 39, 12)
    g.coins((8, 14), (15, 12), (21, 11), (29, 9), (35, 9), (52, 4), (59, 6))
    g.platform(43, 13, 3, 43, 6)
    g.coins((44, 9), (48, 2))
    g.platform(66, 10, 3, 74, 10)
    g.coins((70, 9))
    g.solid(78, 10, 82, 21)
    g.put("X", 80, 9)
    g.flyer(29, 14, 29, 8)                       # rising and falling between two islands
    return g.spec("Sky_islands")


def twin_towers():
    # Up the left tower, across a bridge platform, then down the far side of the right
    # tower. The right tower is a solid pillar, so its ledges can only be reached from
    # its top: no skipping the bridge with a long leap.
    g = Grid(50, 36).solid(0, 35, 49, 35)
    g.spikes(21, 29, 34)                         # don't fall between the towers
    g.put("P", 3, 34)
    left = [(6, 9, 32), (12, 15, 29), (16, 19, 26), (10, 13, 23), (4, 7, 20), (9, 12, 17), (14, 18, 14), (19, 20, 11)]
    for x0, x1, row in left:
        g.solid(x0, row, x1, row)
    g.coins((7, 31), (13, 28), (18, 25), (11, 22), (6, 19), (10, 16), (16, 13))
    g.put("C", 5, 19)
    g.platform(21, 11, 3, 27, 11)                # the bridge
    g.coins((25, 10))
    g.solid(30, 11, 35, 34)                      # the right tower
    g.put("C", 33, 10)
    g.solid(38, 16, 45, 16)
    g.put("E", 42, 15)
    g.solid(40, 22, 47, 22)
    g.solid(36, 28, 41, 28)
    g.coins((37, 13), (44, 15), (46, 20), (38, 26), (47, 31))
    g.put("X", 45, 34)
    return g.spec("Twin_towers")


def spike_maze():
    # Three winding floors full of spikes: right, then left, then right again.
    g = Grid(60, 26).solid(0, 22, 59, 25)
    g.solid(1, 7, 52, 7)                         # top floor, exit gap on the right
    g.put("P", 2, 6)
    g.spikes(10, 12, 6)
    g.solid(20, 5, 20, 6)
    g.spikes(28, 31, 7)
    g.put("E", 40, 6)
    g.coins((11, 3), (20, 3), (29, 4), (45, 6), (55, 10))
    g.solid(6, 14, 58, 14)                       # middle floor, gap on the left
    g.spikes(30, 45, 8)                          # hanging under the top floor
    g.spikes(34, 36, 13)
    g.put("C", 50, 13)
    g.put("E", 20, 13)
    g.coins((35, 10), (25, 13), (12, 13), (3, 17))
    g.spikes(12, 14, 22)                         # bottom floor
    g.spikes(24, 27, 22)
    g.put("E", 35, 21)
    g.spikes(42, 42, 21)
    g.coins((13, 19), (25, 19), (26, 19), (42, 18), (50, 21))
    g.put("X", 56, 21)
    g.replace("E", "S", 35, 21)
    return g.spec("Spike_maze")


def the_summit():
    # The grand finale: pits and enemies, a climb, ferries under hanging spikes, and a
    # last climb to the summit. Three checkpoints.
    g = Grid(120, 30).solid(0, 27, 119, 29)
    g.put("P", 2, 26)
    # 1: the approach.
    g.spikes(8, 10, 27)
    g.put("E", 15, 26)
    g.solid(18, 25, 19, 26)
    g.spikes(22, 25, 27)
    g.coins((9, 24), (18, 23), (23, 23), (24, 23))
    g.put("C", 29, 26)
    # 2: up to the ferries.
    for x0, x1, row in [(32, 35, 24), (38, 41, 21), (34, 37, 18), (40, 44, 15)]:
        g.solid(x0, row, x1, row)
    g.coins((33, 23), (39, 20), (35, 17))
    g.put("C", 43, 14)
    # 3: ferries over a spike chasm, with spikes hanging above.
    g.spikes(45, 118, 26)
    g.solid(46, 10, 82, 10)
    g.spikes(46, 82, 11)
    # Each ferry runs flush from one stop to the next, so you never have to jump
    # under the spikes: wait at the edge, step on, ride, step off.
    g.platform(45, 15, 3, 54, 15)
    g.solid(57, 15, 58, 25)
    g.platform(59, 15, 3, 66, 15)
    g.solid(69, 15, 70, 25)                      # a pillar between the ferries
    g.platform(71, 15, 3, 80, 15)
    g.coins((50, 14), (57, 14), (63, 14), (75, 14))
    g.solid(83, 15, 88, 15)
    g.put("C", 86, 14)
    # 4: the last climb.
    g.solid(91, 12, 94, 12)
    g.solid(96, 9, 99, 9)
    g.coins((92, 11), (97, 8))
    g.platform(101, 9, 3, 101, 4)
    g.coins((102, 6))
    g.solid(105, 4, 118, 4)
    g.put("E", 110, 3)
    g.coins((107, 3), (113, 3))
    g.put("X", 116, 3)
    g.replace("E", "S", 15, 26)                  # the approach has a spiky now
    return g.spec("The_summit")


def ember_steps():
    # Lava pits, a pool crossed on stepping stones, and an enemy to deal with.
    g = Grid(56, 14).solid(0, 11, 55, 13)
    g.put("P", 2, 10)
    g.lava(8, 11, 9, 13)
    g.coins((8, 8), (9, 8))
    g.lava(14, 11, 16, 13)
    g.coins((15, 7))
    g.lava(21, 11, 33, 13)                       # a pool...
    g.solid(24, 11, 25, 13)                      # ...with stepping stones
    g.solid(29, 11, 30, 13)
    g.coins((22, 8), (27, 8), (32, 8))
    g.put("E", 38, 10)
    g.solid(42, 10, 42, 10)                      # keeps the enemy on its side
    g.put("C", 45, 10)
    g.lava(48, 11, 51, 13)                       # a wide one: take a run-up
    g.coins((49, 8), (50, 8))
    g.put("X", 54, 10)
    g.replace("E", "S", 38, 10)
    return g.spec("Ember_steps")


def lava_lake():
    # Ferries across a lava lake, with a pillar to wait on at every stop, and a detour
    # up an elevator to a high ledge.
    g = Grid(84, 16)
    g.solid(1, 12, 5, 15)                        # near shore
    g.put("P", 2, 11)
    g.lava(6, 13, 72, 15)
    g.platform(6, 12, 3, 14, 12)
    g.coins((10, 11))
    g.solid(17, 12, 18, 15)
    g.platform(19, 12, 3, 28, 12)
    g.coins((23, 11))
    g.solid(31, 12, 33, 15)
    g.put("C", 32, 11)
    g.platform(34, 12, 3, 43, 12)
    g.coins((39, 11))
    g.solid(46, 12, 47, 15)
    g.platform(48, 12, 3, 48, 6)                 # elevator
    g.solid(52, 6, 56, 6)                        # high ledge
    g.coins((53, 5), (55, 5))
    g.solid(58, 12, 60, 15)                      # drop down onto this
    g.platform(61, 12, 3, 70, 12)
    g.coins((66, 11))
    g.solid(73, 12, 82, 15)                      # far shore
    g.coins((76, 11), (78, 11))
    g.put("X", 80, 11)
    g.flyer(75, 9, 81, 9)                        # patrolling over the far shore
    return g.spec("Lava_lake")


def hot_tunnels():
    # Tunnels with lava pits in the floor (little headroom to jump them), then a tunnel
    # with spikes hanging just overhead: walk, don't jump.
    g = Grid(64, 16).solid(0, 12, 63, 15)
    g.put("P", 2, 11)
    g.solid(6, 1, 25, 8)                         # tunnel 1
    g.lava(10, 12, 11, 15)
    g.lava(17, 12, 18, 15)
    g.coins((8, 11), (14, 11), (21, 11))
    g.put("C", 29, 11)
    g.coins((30, 8))
    g.solid(34, 1, 55, 8)                        # tunnel 2
    g.spikes(38, 50, 9)
    g.coins((40, 11), (46, 11))
    g.lava(58, 12, 59, 15)
    g.put("X", 61, 11)
    g.flyer(27, 7, 33, 7)                        # guarding the high coin
    return g.spec("Hot_tunnels")


def basalt_columns():
    # Columns of rock at different heights rising out of a lava lake.
    g = Grid(64, 20)
    g.lava(1, 15, 62, 19)
    g.solid(1, 14, 4, 19)
    g.put("P", 2, 13)
    columns = [(8, 9, 13), (13, 15, 11), (19, 20, 12), (24, 27, 10), (31, 32, 8), (36, 38, 10), (42, 43, 9), (47, 48, 11), (52, 54, 9)]
    for x0, x1, top in columns:
        g.solid(x0, top, x1, 19)
    g.put("E", 26, 9)
    g.put("C", 37, 9)
    g.coins((6, 10), (11, 8), (17, 8), (22, 8), (29, 5), (34, 6), (40, 6), (45, 7), (50, 7), (56, 7))
    g.solid(58, 11, 62, 19)
    g.put("X", 61, 10)
    g.flyer(34, 9, 34, 3)                        # between two columns
    return g.spec("Basalt_columns")


def magma_shaft():
    # Climb out of a shaft with lava at the bottom: elevators and ledges, a spike, an
    # enemy.
    g = Grid(28, 44)
    g.lava(1, 41, 26, 43)
    g.solid(1, 40, 6, 43)
    g.put("P", 2, 39)
    g.platform(7, 39, 3, 7, 31)
    g.coins((7, 35))
    g.solid(11, 31, 16, 31)
    g.spikes(14, 14, 30)
    g.coins((12, 30))
    g.solid(19, 28, 23, 28)
    g.put("E", 21, 27)
    g.solid(13, 25, 16, 25)
    g.coins((15, 24))
    g.platform(8, 25, 3, 8, 15)
    g.coins((9, 20))
    g.solid(12, 15, 17, 15)
    g.put("C", 14, 14)
    g.solid(20, 12, 24, 12)
    g.coins((22, 11))
    g.solid(14, 9, 17, 9)
    g.platform(9, 9, 3, 9, 4)
    g.solid(13, 4, 26, 4)
    g.coins((16, 3), (20, 3))
    g.put("X", 24, 3)
    g.replace("E", "S", 21, 27)
    return g.spec("Magma_shaft")


def cinder_descent():
    # Down through five floors, each with lava to get past.
    g = Grid(40, 36).solid(0, 29, 39, 35)
    g.solid(1, 5, 33, 5)
    g.put("P", 2, 4)
    g.lava(14, 5, 16, 5)
    g.coins((15, 2), (36, 8))
    g.solid(6, 11, 38, 11)
    g.lava(22, 11, 24, 11)
    g.coins((23, 8), (3, 14))
    g.solid(1, 17, 33, 17)
    g.lava(10, 17, 12, 17)
    g.put("E", 24, 16)
    g.put("C", 30, 16)
    g.coins((11, 14), (36, 20))
    g.solid(6, 23, 38, 23)
    g.lava(18, 23, 21, 23)
    g.coins((19, 20), (20, 20), (3, 26))
    g.lava(14, 29, 16, 29)
    g.spikes(27, 27, 28)
    g.coins((15, 26), (27, 25))
    g.put("X", 36, 28)
    g.replace("E", "S", 24, 16)
    return g.spec("Cinder_descent")


def ferry_crossing():
    # The long way across a lava lake: ferries flush with every stop, two under hanging
    # spikes (no jumping), one diagonal, and an elevator down.
    g = Grid(100, 18)
    g.lava(1, 15, 98, 17)
    g.solid(1, 13, 4, 17)
    g.put("P", 2, 12)
    g.platform(5, 13, 3, 13, 13)
    g.coins((9, 12))
    g.solid(16, 13, 17, 17)
    g.platform(18, 13, 3, 27, 13)
    g.solid(18, 9, 29, 9)
    g.spikes(18, 29, 10)
    g.coins((23, 12))
    g.solid(30, 13, 32, 17)
    g.put("C", 31, 12)
    g.platform(33, 13, 3, 41, 9)                 # diagonal, up
    g.coins((37, 10))
    g.solid(44, 9, 46, 17)
    g.platform(47, 9, 3, 55, 9)
    g.coins((51, 8))
    g.solid(58, 9, 59, 17)
    g.platform(60, 9, 3, 60, 13)                 # elevator down
    g.solid(63, 13, 64, 17)
    g.platform(65, 13, 3, 74, 13)
    g.coins((70, 12))
    g.solid(77, 13, 78, 17)
    g.put("C", 77, 12)
    g.platform(79, 13, 3, 88, 13)
    g.solid(79, 9, 90, 9)
    g.spikes(79, 90, 10)
    g.coins((84, 12))
    g.solid(91, 13, 98, 17)
    g.coins((93, 12))
    g.put("X", 96, 12)
    return g.spec("Ferry_crossing")


def fire_maze():
    # Three winding floors of lava and spikes: right, left, right.
    g = Grid(64, 28).solid(0, 21, 63, 27)
    g.solid(1, 7, 56, 7)
    g.put("P", 2, 6)
    g.lava(12, 7, 14, 7)
    g.spikes(24, 24, 6)
    g.put("E", 36, 6)
    g.solid(44, 5, 44, 6)
    g.coins((13, 4), (24, 3), (44, 2), (59, 10))
    g.solid(6, 14, 62, 14)
    g.spikes(30, 46, 8)
    g.lava(38, 14, 41, 14)
    g.put("C", 52, 13)
    g.put("E", 20, 13)
    g.coins((39, 11), (40, 11), (28, 13), (3, 17))
    g.lava(12, 21, 14, 21)
    g.lava(26, 21, 29, 21)
    g.put("C", 34, 20)
    g.lava(40, 21, 50, 21)
    g.solid(43, 21, 43, 21)
    g.solid(47, 21, 47, 21)
    g.coins((13, 18), (27, 18), (28, 18), (43, 19), (47, 19))
    g.put("X", 60, 20)
    g.replace("E", "S", 20, 13)
    g.flyer(41, 18, 49, 18)                      # over the stepping stones
    return g.spec("Fire_maze")


def twin_furnaces():
    # Up the left tower above a lava floor, across a bridge, down the far side of a
    # solid pillar (no skipping the bridge).
    g = Grid(56, 36)
    g.solid(1, 34, 20, 35)
    g.lava(21, 33, 33, 35)
    g.solid(40, 34, 54, 35)
    g.put("P", 2, 33)
    left = [(5, 8, 31), (11, 14, 28), (16, 19, 25), (10, 13, 22), (4, 7, 19), (9, 12, 16), (14, 17, 13), (19, 20, 10)]
    for x0, x1, row in left:
        g.solid(x0, row, x1, row)
    g.coins((6, 30), (12, 27), (17, 24), (11, 21), (10, 15), (15, 12))
    g.put("C", 5, 18)
    g.platform(21, 10, 3, 31, 10)                # the bridge
    g.coins((26, 9))
    g.solid(34, 10, 39, 35)                      # the right tower
    g.put("C", 36, 9)
    g.solid(42, 15, 49, 15)
    g.put("E", 46, 14)
    g.solid(44, 21, 52, 21)
    g.solid(40, 27, 46, 27)
    g.coins((41, 12), (51, 19), (42, 25), (48, 32))
    g.put("X", 52, 33)
    g.flyer(44, 18, 51, 18)                      # between the ledges on the way down
    return g.spec("Twin_furnaces")


def heart_of_the_volcano():
    # The finale: lava pits and enemies, a climb, ferries over a lava lake under hanging
    # spikes, and a last climb to the exit. Three checkpoints.
    g = Grid(128, 32).solid(0, 28, 127, 31)
    g.put("P", 2, 27)
    # 1: the approach.
    g.lava(8, 28, 10, 31)
    g.put("E", 15, 27)
    g.solid(19, 26, 20, 27)
    g.lava(23, 28, 26, 31)
    g.coins((9, 25), (19, 24), (24, 24), (25, 24))
    g.put("C", 31, 27)
    # 2: up to the ferries.
    for x0, x1, row in [(34, 37, 25), (40, 43, 22), (36, 39, 19), (42, 46, 16)]:
        g.solid(x0, row, x1, row)
    g.coins((35, 24), (41, 21), (37, 18))
    g.put("C", 44, 15)
    # 3: ferries over the lava lake, flush with each stop, spikes hanging above.
    g.lava(47, 27, 126, 27)
    g.solid(47, 11, 83, 11)
    g.spikes(47, 83, 12)
    g.platform(47, 16, 3, 55, 16)
    g.solid(58, 16, 59, 27)
    g.platform(60, 16, 3, 68, 16)
    g.solid(71, 16, 72, 27)
    g.platform(73, 16, 3, 81, 16)
    g.coins((52, 15), (58, 15), (65, 15), (71, 15), (78, 15))
    g.solid(84, 16, 92, 16)
    g.put("C", 88, 15)
    # 4: the last climb.
    g.solid(95, 13, 98, 13)
    g.solid(100, 10, 103, 10)
    g.coins((96, 12), (101, 9))
    g.platform(105, 10, 3, 105, 4)
    g.coins((106, 7))
    g.solid(109, 4, 126, 4)
    g.put("E", 115, 3)
    g.coins((111, 3), (119, 3))
    g.put("X", 124, 3)
    g.replace("E", "S", 15, 27)
    g.flyer(99, 12, 99, 6)                       # in the last climb
    return g.spec("Heart_of_the_volcano")


def island(g, x0, x1, top, thick=2):
    """A floating block of marble: `thick` rows starting at `top`."""
    g.solid(x0, top, x1, top + thick - 1)


def cloud_steps():
    # Floating islands with gaps over the void. Falling means falling into the sky.
    g = Grid(60, 16)
    island(g, 1, 6, 11)
    g.put("P", 2, 10)
    for x0, x1, top in [(10, 13, 10), (17, 20, 9), (24, 28, 10), (32, 34, 8), (38, 41, 10), (45, 48, 9), (52, 58, 10)]:
        island(g, x0, x1, top)
    g.put("E", 26, 9)
    g.put("C", 39, 9)
    g.coins((8, 7), (15, 6), (22, 6), (30, 5), (43, 6), (50, 7))
    g.flyer(36, 5, 36, 8)                        # rising and falling across the jump
    g.put("X", 56, 9)
    return g.spec("Cloud_steps")


def tower_hop():
    # Towers rising out of the clouds (they go on down out of sight): hop between them.
    g = Grid(70, 24)
    g.solid(1, 18, 5, 23)
    g.put("P", 2, 17)
    towers = [(9, 11, 16), (15, 16, 14), (19, 24, 14), (28, 29, 12), (33, 35, 10), (39, 42, 12), (46, 47, 10), (51, 53, 12), (57, 60, 13)]
    for x0, x1, top in towers:
        g.solid(x0, top, x1, 23)
    g.put("S", 21, 13)
    g.put("C", 40, 11)
    g.coins((7, 14), (13, 11), (26, 10), (31, 8), (37, 8), (44, 8), (55, 10), (62, 9))
    g.flyer(49, 9, 49, 4)
    g.solid(64, 11, 68, 23)
    g.put("X", 66, 10)
    return g.spec("Tower_hop")


def sky_ferries():
    # Ferries between islands, each flush with where it stops: across, an elevator down,
    # across, and diagonally back up. Flyers patrol high above, out of the ferries' way.
    g = Grid(92, 18)
    island(g, 1, 4, 7)
    g.put("P", 2, 6)
    g.platform(5, 7, 3, 13, 7)
    g.coins((9, 6))
    island(g, 16, 18, 7)
    g.platform(19, 7, 3, 27, 7)
    g.coins((23, 6))
    island(g, 30, 33, 7)
    g.put("C", 31, 6)
    g.flyer(31, 2, 36, 2)
    g.platform(34, 7, 3, 34, 12)                 # elevator down
    g.coins((36, 10))
    island(g, 37, 40, 12)
    g.coins((38, 11), (39, 11))
    g.platform(41, 12, 3, 49, 12)
    g.coins((45, 11))
    island(g, 52, 53, 12)
    g.platform(54, 12, 3, 62, 7)                 # diagonal, back up
    g.flyer(58, 2, 64, 2)
    island(g, 65, 67, 7)
    g.platform(68, 7, 3, 76, 7)
    g.coins((72, 6))
    island(g, 79, 82, 7)
    g.put("C", 80, 6)
    g.coins((84, 4))
    island(g, 86, 90, 7)
    g.put("X", 88, 6)
    return g.spec("Sky_ferries")


def windy_spire():
    # Up a spire into the sunset: ledges, two elevators, flyers in the air between.
    g = Grid(30, 46)
    island(g, 1, 8, 44)
    g.put("P", 2, 43)
    for x0, x1, row in [(10, 13, 41), (16, 19, 38), (22, 25, 35), (17, 20, 32), (11, 14, 29)]:
        island(g, x0, x1, row, 1)
    g.coins((11, 40), (17, 37), (24, 34), (18, 31))
    g.put("C", 12, 28)
    g.platform(6, 29, 3, 6, 20)
    g.coins((6, 24))
    island(g, 10, 15, 20, 1)
    g.put("S", 12, 19)
    g.flyer(16, 25, 22, 25)
    for x0, x1, row in [(18, 21, 17), (24, 27, 14), (19, 22, 11)]:
        island(g, x0, x1, row, 1)
    g.coins((19, 16), (25, 13), (20, 10))
    g.platform(13, 11, 3, 13, 4)
    g.coins((14, 7))
    island(g, 17, 28, 4, 1)
    g.flyer(22, 1, 26, 1)
    g.coins((20, 3))
    g.put("X", 26, 3)
    return g.spec("Windy_spire")


def flyer_flock():
    # Island to island with a flock of flyers rising and falling in the gaps: time your
    # jumps, or bounce off them.
    g = Grid(84, 18)
    island(g, 1, 5, 12)
    g.put("P", 2, 11)
    islands = [(9, 12), (17, 20), (25, 29), (34, 37), (42, 45), (50, 54), (59, 62), (67, 70)]
    for x0, x1 in islands:
        island(g, x0, x1, 12)
    for x in (7, 15, 23, 32, 40, 48, 57, 65, 73):
        g.flyer(x, 6, x, 11)
    g.put("C", 35, 11)
    g.coins((7, 8), (15, 8), (23, 8), (32, 8), (40, 8), (48, 8), (57, 8), (65, 8), (73, 8))
    island(g, 75, 82, 12)
    g.put("X", 80, 11)
    return g.spec("Flyer_flock")


def broken_bridge():
    # A long bridge with pieces missing: jump the small gaps, ferry across the big ones,
    # and get past the spikies walking it.
    g = Grid(100, 16)
    for x0, x1 in [(1, 14), (18, 30), (34, 45), (55, 66), (70, 80), (89, 98)]:
        island(g, x0, x1, 10, 1)
    g.put("P", 2, 9)
    g.put("S", 24, 9)
    g.flyer(16, 6, 16, 9)
    g.spikes(39, 39, 9)
    g.platform(46, 10, 3, 52, 10)
    g.put("C", 58, 9)
    g.put("S", 63, 9)
    g.put("E", 75, 9)
    g.platform(81, 10, 3, 86, 10)
    g.coins((16, 7), (32, 7), (39, 6), (50, 9), (68, 7), (84, 9), (93, 9))
    g.put("X", 96, 9)
    return g.spec("Broken_bridge")


def cloud_descent():
    # Down from the top through floating islands to the exit far below.
    g = Grid(40, 40)
    island(g, 1, 8, 4)
    g.put("P", 2, 3)
    for x0, x1, row in [(11, 15, 8), (18, 22, 12), (10, 14, 16), (3, 7, 20), (12, 16, 24), (20, 24, 27), (27, 31, 30), (20, 25, 33)]:
        island(g, x0, x1, row)
    g.put("C", 5, 19)
    g.put("S", 22, 26)
    g.flyer(17, 14, 17, 10)
    g.flyer(9, 22, 9, 18)
    g.coins((13, 7), (20, 11), (12, 15), (5, 18), (14, 23), (29, 29), (22, 32))
    island(g, 28, 36, 36)
    g.put("X", 34, 35)
    return g.spec("Cloud_descent")


def gilded_maze():
    # Three golden floors: right, then left, then right, with spikes, spikies and flyers.
    g = Grid(64, 28).solid(0, 24, 63, 27)
    g.solid(1, 7, 56, 7)
    g.put("P", 2, 6)
    g.spikes(12, 14, 6)
    g.put("S", 30, 6)
    g.coins((13, 3), (30, 4), (45, 6), (59, 10))
    g.solid(6, 15, 62, 15)
    g.spikes(20, 40, 8)
    g.flyer(30, 11, 44, 11)
    g.spikes(46, 48, 14)
    g.put("C", 55, 14)
    g.coins((47, 11), (25, 14), (3, 18))
    g.put("S", 20, 23)
    g.spikes(30, 33, 24)
    g.flyer(40, 21, 48, 19)
    g.coins((31, 20), (32, 20), (44, 23), (52, 23))
    g.put("X", 60, 23)
    return g.spec("Gilded_maze")


def twin_spires():
    # Up one spire, across a bridge platform, down the far side of the other. Nothing
    # below but sky.
    g = Grid(56, 38)
    island(g, 1, 8, 35)
    g.put("P", 2, 34)
    left = [(10, 13, 32), (15, 18, 29), (9, 12, 26), (3, 6, 23), (8, 11, 20), (13, 16, 17), (18, 20, 14), (22, 23, 11)]
    for x0, x1, row in left:
        island(g, x0, x1, row, 1)
    g.coins((11, 31), (16, 28), (10, 25), (4, 22), (9, 19), (14, 16), (19, 13))
    g.put("C", 5, 22)
    g.platform(24, 11, 3, 33, 11)                # the bridge
    g.flyer(28, 7, 28, 3)
    g.coins((30, 10))
    g.solid(36, 11, 41, 37)                      # the far spire
    g.put("C", 38, 10)
    island(g, 44, 51, 16, 1)
    g.put("S", 48, 15)
    island(g, 42, 47, 22, 1)
    island(g, 47, 53, 28, 1)
    g.flyer(49, 19, 49, 25)
    g.coins((43, 13), (50, 14), (43, 20), (52, 26))
    island(g, 43, 49, 34, 1)
    g.put("X", 46, 33)
    return g.spec("Twin_spires")


def sky_throne():
    # The finale: islands with spikies and flyers, a climb, ferries under hanging spikes,
    # and an elevator to the throne. Three checkpoints.
    g = Grid(130, 34)
    island(g, 1, 6, 28)
    g.put("P", 2, 27)
    # 1: the islands.
    for x0, x1, row in [(10, 14, 27), (18, 24, 26), (28, 32, 27)]:
        island(g, x0, x1, row)
    g.put("S", 21, 25)
    g.flyer(16, 22, 16, 26)
    g.put("C", 30, 26)
    g.coins((8, 24), (12, 25), (26, 23))
    # 2: up to the ferries.
    for x0, x1, row in [(35, 38, 24), (41, 44, 21), (37, 40, 18), (43, 47, 15)]:
        island(g, x0, x1, row, 1)
    g.coins((36, 23), (42, 20), (38, 17))
    g.put("C", 45, 14)
    # 3: ferries flush with pillars, under hanging spikes: no jumping.
    g.solid(48, 10, 86, 10)
    g.spikes(48, 86, 11)
    g.platform(48, 15, 3, 56, 15)
    g.solid(59, 15, 60, 33)
    g.platform(61, 15, 3, 69, 15)
    g.solid(72, 15, 73, 33)
    g.platform(74, 15, 3, 82, 15)
    g.coins((53, 14), (59, 14), (66, 14), (72, 14), (79, 14))
    island(g, 85, 93, 15, 1)
    g.put("C", 89, 14)
    # 4: the throne.
    island(g, 96, 99, 12, 1)
    island(g, 101, 104, 9, 1)
    g.flyer(100, 7, 100, 3)
    g.coins((97, 11), (102, 8))
    g.platform(106, 9, 3, 106, 6)
    island(g, 110, 128, 6, 1)
    g.put("S", 117, 5)
    g.coins((112, 5), (121, 5))
    g.put("X", 125, 5)
    return g.spec("Sky_throne")


LEVELS = [first_steps(), ruins(), spike_garden(), moving_on(), the_climb(),
          spike_bridges(), platform_hop(), cavern(), tower(), finale(),
          stairway(), enemy_alley(), elevator_shaft(), descent(), ferry_line(),
          needle_eye(), sky_islands(), twin_towers(), spike_maze(), the_summit(),
          ember_steps(), lava_lake(), hot_tunnels(), basalt_columns(), magma_shaft(),
          cinder_descent(), ferry_crossing(), fire_maze(), twin_furnaces(), heart_of_the_volcano(),
          cloud_steps(), tower_hop(), sky_ferries(), windy_spire(), flyer_flock(),
          broken_bridge(), cloud_descent(), gilded_maze(), twin_spires(), sky_throne()]


# --- entity definitions --------------------------------------------------------------

LAYER_COLLISION, LAYER_ENTITIES = 1, 2
ENT = {
    # name: uid, w, h, color, pivot, maxCount, resizable
    "PlayerStart": dict(uid=3, w=12, h=14, color="#F2BF40", pivot=(0.5, 1), max=1),
    "Enemy": dict(uid=4, w=14, h=12, color="#E04848", pivot=(0.5, 1), max=0),
    "Exit": dict(uid=5, w=16, h=24, color="#73CCFF", pivot=(0.5, 1), max=1),
    "Checkpoint": dict(uid=6, w=8, h=16, color="#66E68C", pivot=(0.5, 1), max=0),
    "Coin": dict(uid=7, w=8, h=8, color="#FFCC33", pivot=(0.5, 0.5), max=0),
    "MovingPlatform": dict(uid=8, w=48, h=8, color="#9E7352", pivot=(0, 0), max=0, resizable=True),
    "Spiky": dict(uid=10, w=14, h=12, color="#8F66D1", pivot=(0.5, 1), max=0),
    "Flyer": dict(uid=11, w=14, h=10, color="#F578B8", pivot=(0.5, 0.5), max=0),
}
# Each entity's "end" Point field needs its own uid.
FIELD_END_UID = {"MovingPlatform": 9, "Flyer": 12}
LEVEL_UID_BASE = 20
NEXT_UID = LEVEL_UID_BASE + len(LEVELS) + 1


def layer_def(identifier, typ, uid, ui_color, int_values):
    return {
        "__type": typ, "identifier": identifier, "type": typ, "uid": uid, "doc": None,
        "uiColor": ui_color, "gridSize": G, "guideGridWid": 0, "guideGridHei": 0,
        "displayOpacity": 1, "inactiveOpacity": 1, "hideInList": False,
        "hideFieldsWhenInactive": typ == "IntGrid", "canSelectWhenInactive": True,
        "renderInWorldView": True, "pxOffsetX": 0, "pxOffsetY": 0,
        "parallaxFactorX": 0, "parallaxFactorY": 0, "parallaxScaling": True,
        "requiredTags": [], "excludedTags": [], "autoTilesKilledByOtherLayerUid": None,
        "uiFilterTags": [], "useAsyncRender": False, "intGridValues": int_values,
        "intGridValuesGroups": [], "autoRuleGroups": [], "autoSourceLayerDefUid": None,
        "tilesetDefUid": None, "tilePivotX": 0, "tilePivotY": 0, "biomeFieldUid": None,
    }


def end_field_def(identifier):
    # Mirrors the "patrol" Point field of the official sample, as a single Point.
    doc = {
        "MovingPlatform": "Grid cell the platform's top-left corner travels to.",
        "Flyer": "Grid cell whose center the flyer flies to.",
    }[identifier]
    return {
        "identifier": "end", "doc": doc,
        "__type": "Point", "uid": FIELD_END_UID[identifier], "type": "F_Point", "isArray": False,
        "canBeNull": True, "arrayMinLength": None, "arrayMaxLength": None,
        "editorDisplayMode": "PointPath", "editorDisplayScale": 1, "editorDisplayPos": "Above",
        "editorLinkStyle": "ArrowsLine", "editorDisplayColor": None, "editorAlwaysShow": False,
        "editorShowInWorld": True, "editorCutLongValues": True, "editorTextSuffix": None,
        "editorTextPrefix": None, "useForSmartColor": False, "exportToToc": False,
        "searchable": False, "min": None, "max": None, "regex": None, "acceptFileTypes": None,
        "defaultOverride": None, "textLanguageMode": None, "symmetricalRef": False,
        "autoChainRef": False, "allowOutOfLevelRef": True, "allowedRefs": "OnlySame",
        "allowedRefsEntityUid": None, "allowedRefTags": [], "tilesetUid": None,
    }


def entity_def(identifier, d):
    resizable = d.get("resizable", False)
    return {
        "identifier": identifier, "uid": d["uid"], "tags": [], "exportToToc": False,
        "allowOutOfBounds": False, "doc": None, "width": d["w"], "height": d["h"],
        "resizableX": resizable, "resizableY": False,
        "minWidth": 16 if resizable else None, "maxWidth": None,
        "minHeight": None, "maxHeight": None, "keepAspectRatio": False, "tileOpacity": 1,
        "fillOpacity": 0.6, "lineOpacity": 1, "hollow": False, "color": d["color"],
        "renderMode": "Rectangle", "showName": True, "tilesetId": None,
        "tileRenderMode": "FitInside", "tileRect": None, "uiTileRect": None,
        "nineSliceBorders": [], "maxCount": d["max"],
        "limitScope": "PerLevel", "limitBehavior": "MoveLastOne" if d["max"] == 1 else "PreventAdding",
        "pivotX": d["pivot"][0], "pivotY": d["pivot"][1],
        "fieldDefs": [end_field_def(identifier)] if identifier in FIELD_END_UID else [],
    }


def entity_instance(identifier, cx, cy, world_x, world_y, width=None, fields=()):
    d = ENT[identifier]
    w = width if width is not None else d["w"]
    h = d["h"]
    px_, py_ = d["pivot"]
    # Where the pivot lands for an object placed in cell (cx, cy):
    if identifier == "MovingPlatform":
        px = [cx * G, cy * G]
    elif identifier in ("Coin", "Flyer"):
        px = [cx * G + G // 2, cy * G + G // 2]
    else:
        px = [cx * G + G // 2, (cy + 1) * G]
    return {
        "__identifier": identifier, "__grid": [cx, cy], "__pivot": [px_, py_],
        "__tags": [], "__tile": None, "__smartColor": d["color"], "iid": iid(),
        "width": w, "height": h, "defUid": d["uid"], "px": px,
        "fieldInstances": list(fields), "__worldX": world_x + px[0], "__worldY": world_y + px[1],
    }


def point_field(identifier, cx, cy):
    return {
        "__identifier": "end", "__type": "Point", "__value": {"cx": cx, "cy": cy},
        "__tile": None, "defUid": FIELD_END_UID[identifier],
        "realEditorValues": [{"id": "V_String", "params": [f"{cx},{cy}"]}],
    }


def layer_instance(identifier, typ, def_uid, level_uid, w, h, csv, ents):
    return {
        "__identifier": identifier, "__type": typ, "__cWid": w, "__cHei": h,
        "__gridSize": G, "__opacity": 1, "__pxTotalOffsetX": 0, "__pxTotalOffsetY": 0,
        "__tilesetDefUid": None, "__tilesetRelPath": None, "iid": iid(),
        "levelId": level_uid, "layerDefUid": def_uid, "pxOffsetX": 0, "pxOffsetY": 0,
        "visible": True, "optionalRules": [], "intGridCsv": csv, "autoLayerTiles": [],
        "seed": random.randrange(10_000_000), "overrideTilesetUid": None,
        "gridTiles": [], "entityInstances": ents,
    }


def ruler(width):
    tens = "".join(str((i // 10) % 10) for i in range(width))
    ones = "".join(str(i % 10) for i in range(width))
    return f"     {tens}\n     {ones}"


def build_level(index, spec, world_x):
    rows = spec["rows"]
    h, w = len(rows), len(rows[0])
    assert all(len(r) == w for r in rows), f"{spec['name']}: rows differ in length"
    csv_rows, ents = [], []
    print(f"\n{spec['name']} ({w}x{h})\n{ruler(w)}", file=sys.stderr)
    for cy, row in enumerate(rows):
        print(f"{cy:3}  {row}", file=sys.stderr)
        csv_row = []
        for cx, ch in enumerate(row):
            csv_row.append({"#": 1, "^": 2, "~": 3}.get(ch, 0))
            name = {"P": "PlayerStart", "E": "Enemy", "S": "Spiky", "X": "Exit", "C": "Checkpoint", "o": "Coin"}.get(ch)
            if name:
                ents.append(entity_instance(name, cx, cy, world_x, 0))
        csv_rows.append(csv_row)
    for (cx, cy, tiles, ex, ey) in spec["platforms"]:
        fields = [point_field("MovingPlatform", ex, ey)]
        ents.append(entity_instance("MovingPlatform", cx, cy, world_x, 0, width=tiles * G, fields=fields))
    for (cx, cy, ex, ey) in spec.get("flyers", []):
        ents.append(entity_instance("Flyer", cx, cy, world_x, 0, fields=[point_field("Flyer", ex, ey)]))
    level_uid = LEVEL_UID_BASE + index
    csv_placeholder = f"__CSV_{index}__"
    level = {
        "identifier": spec["name"], "iid": iid(), "uid": level_uid,
        "worldX": world_x, "worldY": 0, "worldDepth": 0, "pxWid": w * G, "pxHei": h * G,
        "__bgColor": "#1A1C29", "bgColor": None, "useAutoIdentifier": False,
        "bgRelPath": None, "bgPos": None, "bgPivotX": 0.5, "bgPivotY": 0.5,
        "__smartColor": "#8E8E98", "__bgPos": None, "externalRelPath": None,
        "fieldInstances": [],
        "layerInstances": [
            layer_instance("Entities", "Entities", LAYER_ENTITIES, level_uid, w, h, [], ents),
            layer_instance("Collision", "IntGrid", LAYER_COLLISION, level_uid, w, h, csv_placeholder, []),
        ],
        "__neighbours": [],
    }
    return level, csv_placeholder, csv_rows, w * G


def main(out_path, force=False):
    levels, csvs, world_x = [], [], 0
    for i, spec in enumerate(LEVELS):
        level, placeholder, csv_rows, px_w = build_level(i, spec, world_x)
        levels.append(level)
        csvs.append((placeholder, csv_rows))
        world_x += px_w + 64  # lay levels out side by side in LDtk's world view

    project = {
        "__header__": {
            "fileType": "LDtk Project JSON", "app": "LDtk", "doc": "https://ldtk.io/json",
            "schema": "https://ldtk.io/files/JSON_SCHEMA.json",
            "appAuthor": "Sebastien 'deepnight' Benard", "appVersion": "1.5.3",
            "url": "https://ldtk.io",
        },
        "iid": iid(), "jsonVersion": "1.5.3", "appBuildId": 473702, "nextUid": NEXT_UID,
        "identifierStyle": "Capitalize", "toc": [], "worldLayout": "Free",
        "worldGridWidth": 256, "worldGridHeight": 256,
        "defaultLevelWidth": 640, "defaultLevelHeight": 256,
        "defaultPivotX": 0.5, "defaultPivotY": 1, "defaultGridSize": G,
        "defaultEntityWidth": 16, "defaultEntityHeight": 16,
        "bgColor": "#40465B", "defaultLevelBgColor": "#1A1C29", "minifyJson": False,
        "externalLevels": False, "exportTiled": False, "simplifiedExport": False,
        "imageExportMode": "None", "exportLevelBg": True, "pngFilePattern": None,
        "backupOnSave": False, "backupLimit": 10, "backupRelPath": None,
        "levelNamePattern": "Level_%idx", "tutorialDesc": None, "customCommands": [],
        "flags": [], "worlds": [], "dummyWorldIid": iid(),
        "defs": {
            "layers": [
                layer_def("Entities", "Entities", LAYER_ENTITIES, "#0099DB", []),
                layer_def("Collision", "IntGrid", LAYER_COLLISION, "#E4A672", [
                    {"value": 1, "identifier": "solid", "color": "#5A6078", "tile": None, "groupUid": 0},
                    {"value": 2, "identifier": "spikes", "color": "#C8CCE0", "tile": None, "groupUid": 0},
                    {"value": 3, "identifier": "lava", "color": "#FF6A1F", "tile": None, "groupUid": 0},
                ]),
            ],
            "entities": [entity_def(k, v) for k, v in ENT.items()],
            "tilesets": [], "enums": [], "externalEnums": [], "levelFields": [],
        },
        "levels": levels,
    }

    text = json.dumps(project, indent="\t")
    for placeholder, csv_rows in csvs:
        rows = ",\n".join("\t\t\t\t\t\t" + ",".join(str(v) for v in r) for r in csv_rows)
        text = text.replace(f'"{placeholder}"', "[\n" + rows + "\n\t\t\t\t\t]")
    json.loads(text)
    text += "\n"
    try:
        with open(out_path) as f:
            current = f.read()
    except FileNotFoundError:
        current = None
    if current == text:
        print(f"{out_path} is already up to date.", file=sys.stderr)
        return
    if current is not None and not force:
        print(
            f"{out_path} differs from what this script would write. If it was edited in\n"
            "LDtk, overwriting would lose those edits. Re-run with --force to overwrite.",
            file=sys.stderr,
        )
        sys.exit(1)
    with open(out_path, "w") as f:
        f.write(text)
    print(f"Wrote {out_path}.", file=sys.stderr)


if __name__ == "__main__":
    args = [a for a in sys.argv[1:] if a != "--force"]
    if len(args) != 1:
        sys.exit(__doc__)
    main(args[0], force="--force" in sys.argv[1:])
