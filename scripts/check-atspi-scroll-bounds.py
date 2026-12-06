"""Check scrolling bounds and hit testing through the Linux accessibility bus."""
import subprocess
import sys

from atspi_support import Atspi, enable_screen_reader, find, wait


def bounds(node):
    rect = node.get_component_iface().get_extents(Atspi.CoordType.SCREEN)
    return rect.x, rect.y, rect.width, rect.height


def name_at(window, x, y):
    node = window.get_component_iface().get_accessible_at_point(
        x, y, Atspi.CoordType.SCREEN
    )
    return node.get_name() if node is not None else None


def main(executable):
    enable_screen_reader()
    with subprocess.Popen([executable, "--component", "scroll"]) as app:
        try:
            desktop = Atspi.get_desktop(0)
            first_name = "Vertical item 3"
            target_name = "Vertical item 8"
            first = wait(lambda: find(desktop, first_name), app)
            target = wait(lambda: find(desktop, target_name), app)
            window = first.get_parent()
            while window and window.get_role() not in (Atspi.Role.FRAME, Atspi.Role.WINDOW):
                window = window.get_parent()
            assert window is not None, "The label must belong to a window"

            def first_visible_bounds():
                rect = bounds(first)
                x, y, width, height = rect
                if name_at(window, x + width // 2, y + height // 2) == first_name:
                    return rect
                return None

            before = wait(first_visible_bounds, app)
            assert target.get_component_iface().scroll_to(Atspi.ScrollType.ANYWHERE)

            def target_reached():
                x, y, width, height = bounds(target)
                center = x + width // 2, y + height // 2
                return bounds(first)[1] < before[1] and name_at(window, *center) == target_name

            wait(target_reached, app)
            assert bounds(first)[2:] == before[2:]
            print("Verified scroll-to, moved label bounds and the new hit target over AT-SPI.")
        finally:
            app.terminate()
            app.wait(timeout=5)


if __name__ == "__main__":
    main(sys.argv[1])
