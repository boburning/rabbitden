"""Locate a visible control in a native GTK dialog via AT-SPI."""

import sys

import gi

gi.require_version("Atspi", "2.0")
from gi.repository import Atspi


def find_visible(node, name, roles=None):
    if (
        node.get_name() == name
        and (roles is None or node.get_role() in roles)
        and node.get_state_set().contains(Atspi.StateType.SHOWING)
    ):
        return node
    for index in range(node.get_child_count()):
        child = node.get_child_at_index(index)
        if child:
            match = find_visible(child, name, roles)
            if match:
                return match
    return None


dialog = find_visible(
    Atspi.get_desktop(0),
    sys.argv[1],
    {Atspi.Role.FILE_CHOOSER, Atspi.Role.DIALOG, Atspi.Role.FRAME, Atspi.Role.WINDOW},
)
control = find_visible(dialog, sys.argv[2]) if dialog else None
if not control:
    sys.exit(2)
rect = Atspi.Component.get_extents(control, Atspi.CoordType.SCREEN)
print(rect.x + rect.width // 2, rect.y + rect.height // 2)
