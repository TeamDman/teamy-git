package app.teamy.git;

import java.util.List;

/** A paste-ready reference to exactly the rows present on one diff page. */
final class DiffReference {
    private DiffReference() {}

    static final class Line {
        final String kind;
        final Long base, head;
        final String text;

        Line(String kind, Long base, Long head, String text) {
            this.kind = kind;
            this.base = base;
            this.head = head;
            this.text = text;
        }

        char marker() {
            if ("added".equals(kind)) return '+';
            if ("deleted".equals(kind)) return '-';
            return ' ';
        }
    }

    static String markdown(String review, String path, List<Line> lines) {
        if (lines.isEmpty()) throw new IllegalArgumentException("A diff reference needs at least one line.");
        StringBuilder snippet = new StringBuilder();
        Long base = null, head = null;
        for (Line line : lines) {
            if (skipsAfter(base, line.base) || skipsAfter(head, line.head)) {
                snippet.append("… omitted context …\n");
                base = head = null;
            }
            snippet.append(line.marker()).append(line.text).append('\n');
            if (line.base != null) base = line.base;
            if (line.head != null) head = line.head;
        }
        String fence = backticks(Math.max(3, longestBackticks(snippet) + 1));
        return "Review: " + inlineCode(review) + "\n"
                + "File: " + inlineCode(path) + "\n"
                + "Base: " + ranges(lines, false) + "\n"
                + "Head: " + ranges(lines, true) + "\n\n"
                + "Selected diff rows from this page only (" + inlineCode("-") + " Base, "
                + inlineCode("+") + " Head, space context). Gaps between line ranges are not included.\n\n"
                + fence + "diff\n" + snippet + fence;
    }

    private static boolean skipsAfter(Long previous, Long current) {
        return previous != null && current != null && current > previous && current - previous > 1;
    }

    static String rowLabel(Line line) {
        if (line.base != null && line.head != null) {
            return "Base line " + line.base + ", Head line " + line.head;
        }
        if (line.base != null) return "Base line " + line.base + ", deleted";
        if (line.head != null) return "Head line " + line.head + ", added";
        return "Diff row";
    }

    private static String ranges(List<Line> lines, boolean head) {
        StringBuilder result = new StringBuilder();
        Long start = null, end = null;
        for (Line line : lines) {
            Long current = head ? line.head : line.base;
            if (current == null) continue;
            if (end != null && end != Long.MAX_VALUE && current == end + 1) {
                end = current;
            } else {
                if (start != null) appendRange(result, start, end);
                start = end = current;
            }
        }
        if (start != null) appendRange(result, start, end);
        return result.length() == 0 ? "none" : result.toString();
    }

    private static void appendRange(StringBuilder output, long start, long end) {
        if (output.length() > 0) output.append(", ");
        output.append(start);
        if (end != start) output.append('–').append(end);
    }

    private static String inlineCode(String value) {
        String clean = value.replace('\r', ' ').replace('\n', ' ');
        String wrapper = backticks(longestBackticks(clean) + 1);
        String tick = backticks(1);
        boolean pad = clean.startsWith(tick) || clean.endsWith(tick)
                || (clean.startsWith(" ") && clean.endsWith(" ") && !clean.trim().isEmpty());
        return pad ? wrapper + " " + clean + " " + wrapper : wrapper + clean + wrapper;
    }

    private static int longestBackticks(CharSequence text) {
        int longest = 0, current = 0;
        for (int i = 0; i < text.length(); i++) {
            current = text.charAt(i) == 96 ? current + 1 : 0;
            longest = Math.max(longest, current);
        }
        return longest;
    }

    private static String backticks(int count) {
        StringBuilder result = new StringBuilder(count);
        while (count-- > 0) result.append((char) 96);
        return result.toString();
    }
}
