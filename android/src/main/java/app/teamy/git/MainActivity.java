package app.teamy.git;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.res.ColorStateList;
import android.content.res.Configuration;
import android.graphics.drawable.ColorDrawable;
import android.graphics.drawable.RippleDrawable;
import android.content.ClipboardManager;
import android.content.ClipData;
import android.os.Bundle;
import android.os.PersistableBundle;
import android.graphics.Typeface;
import android.text.InputType;
import android.text.Layout;
import android.text.TextUtils;
import android.text.Editable;
import android.text.TextWatcher;
import android.view.Gravity;
import android.view.MotionEvent;
import android.view.ScaleGestureDetector;
import android.view.View;
import android.view.ViewGroup;
import android.view.WindowInsets;
import android.view.WindowInsetsController;
import android.widget.Button;
import android.widget.CheckBox;
import android.widget.Toast;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.HorizontalScrollView;
import android.widget.PopupMenu;
import android.widget.ScrollView;
import android.widget.TextView;
import java.io.IOException;
import java.net.ConnectException;
import java.net.SocketTimeoutException;
import java.net.UnknownHostException;
import java.util.ArrayList;
import java.util.Locale;
import java.util.concurrent.Callable;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.function.Consumer;
import javax.net.ssl.SSLException;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

public final class MainActivity extends Activity {
    private static final int BG = 0xff10151d, PANEL = 0xff1b2531, FG = 0xffedf4fc,
            MUTED = 0xffa4b5ca, TEAL = 0xff70e7cf, RED = 0xffffa9b2;
    private static final float MIN_CODE_SP = 9f, MAX_CODE_SP = 26f;
    private float codeSp = 13f;
    private Boolean diffWrapOverride;
    private Runnable refreshDiffOrientation;
    private Runnable cancelDiffSelection;
    private boolean diffStatusHidden;
    private final ExecutorService executor = Executors.newSingleThreadExecutor();
    private LinearLayout root;
    private ReviewApi api;
    private JSONObject review;
    private String address = "";
    private ConnectionStore connections;
    private boolean demo;
    private int generation, fileScroll, fileId, offset;
    private final ArrayList<Integer> backpages = new ArrayList<>();
    private enum Screen { CONNECT, FILES, DIFF }
    private Screen screen = Screen.CONNECT;

    @Override public void onCreate(Bundle state) {
        super.onCreate(state);
        connections = new ConnectionStore(this);
        address = connections.address();
        connectScreen("");
    }

    @Override public void onConfigurationChanged(Configuration configuration) {
        super.onConfigurationChanged(configuration);
        if (refreshDiffOrientation != null) refreshDiffOrientation.run();
    }

    @Override protected void onDestroy() {
        generation++;
        executor.shutdownNow();
        super.onDestroy();
    }

    @Override @SuppressWarnings("deprecation") public void onBackPressed() {
        if (cancelDiffSelection != null) {
            cancelDiffSelection.run();
            return;
        }
        generation++;
        if (screen == Screen.DIFF) showFiles();
        else if (screen == Screen.FILES) connectScreen("");
        else super.onBackPressed();
    }

    private int dp(int value) { return Math.round(value * getResources().getDisplayMetrics().density); }

    private void initializePage(Screen which, boolean compact) {
        setDiffStatusHidden(false);
        screen = which;
        refreshDiffOrientation = null;
        cancelDiffSelection = null;
        int horizontal = dp(compact ? 0 : 14);
        int vertical = dp(compact ? 0 : 9);
        root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setBackgroundColor(BG);
        root.setPadding(horizontal, vertical, horizontal, vertical);
        root.setOnApplyWindowInsetsListener((view, insets) -> {
            if (android.os.Build.VERSION.SDK_INT >= 30) {
                android.graphics.Insets system = insets.getInsets(
                        WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout() | WindowInsets.Type.ime());
                // Hiding status icons does not remove the portrait camera-cutout inset.
                // The diff can draw into that top strip in reading mode; keep side and
                // bottom protection for landscape cutouts and the navigation area.
                int top = which == Screen.DIFF && diffStatusHidden ? 0 : system.top;
                view.setPadding(horizontal + system.left, vertical + top,
                        horizontal + system.right, vertical + system.bottom);
            }
            return insets;
        });
        if (android.os.Build.VERSION.SDK_INT < 30) root.setFitsSystemWindows(true);
        setContentView(root);
    }

    private void page(Screen which, String heading, String detail, Runnable back) {
        initializePage(which, false);
        if (back != null) root.addView(button("‹  Back", back));
        TextView name = label(heading, 24, TEAL);
        name.setTypeface(null, Typeface.BOLD);
        root.addView(name);
        if (!detail.isEmpty()) root.addView(label(detail, 14, MUTED));
    }

    private Button diffAction(String text, String description, int width, LinearLayout toolbar) {
        Button action = new Button(this, null, android.R.attr.borderlessButtonStyle);
        action.setText(text);
        action.setContentDescription(description);
        action.setTextColor(FG);
        action.setTextSize(13);
        action.setAllCaps(false);
        action.setSingleLine(true);
        action.setMinWidth(0);
        action.setMinimumWidth(0);
        action.setPadding(0, 0, 0, 0);
        action.setBackground(new RippleDrawable(ColorStateList.valueOf(0x3370e7cf),
                null, new ColorDrawable(0xffffffff)));
        toolbar.addView(action, new LinearLayout.LayoutParams(dp(width), -1));
        return action;
    }

    private LinearLayout diffToolbar(String title, String path) {
        initializePage(Screen.DIFF, true);
        LinearLayout toolbar = new LinearLayout(this);
        toolbar.setOrientation(LinearLayout.HORIZONTAL);
        toolbar.setGravity(Gravity.CENTER_VERTICAL);
        toolbar.setBackgroundColor(PANEL);
        root.addView(toolbar, new LinearLayout.LayoutParams(-1, dp(48)));
        Button back = diffAction("‹", "Back to changed files", 44, toolbar);
        back.setTextSize(24);
        back.setOnClickListener(v -> { generation++; showFiles(); });
        TextView name = label(title, 16, FG);
        name.setTypeface(null, Typeface.BOLD);
        name.setSingleLine(true);
        name.setEllipsize(TextUtils.TruncateAt.END);
        name.setGravity(Gravity.CENTER_VERTICAL);
        name.setPadding(dp(3), 0, dp(4), 0);
        if (!path.isEmpty()) {
            name.setContentDescription(path);
            name.setOnLongClickListener(v -> {
                new AlertDialog.Builder(this).setTitle("File path").setMessage(path)
                        .setNeutralButton("Copy file path", (dialog, which) -> copyText("File path", path))
                        .setPositiveButton("Done", null).show();
                return true;
            });
        }
        toolbar.addView(name, new LinearLayout.LayoutParams(0, -1, 1));
        return toolbar;
    }

    @SuppressWarnings("deprecation")
    private void setDiffStatusHidden(boolean hidden) {
        if (diffStatusHidden == hidden) return;
        if (android.os.Build.VERSION.SDK_INT >= 30) {
            WindowInsetsController controller = getWindow().getInsetsController();
            if (controller == null) return;
            if (hidden) {
                controller.setSystemBarsBehavior(WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE);
                controller.hide(WindowInsets.Type.statusBars());
            } else {
                controller.show(WindowInsets.Type.statusBars());
            }
        } else {
            View decor = getWindow().getDecorView();
            int flags = decor.getSystemUiVisibility();
            int mode = View.SYSTEM_UI_FLAG_FULLSCREEN | View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY;
            decor.setSystemUiVisibility(hidden ? flags | mode : flags & ~mode);
        }
        diffStatusHidden = hidden;
        // The cutout may leave the inset values unchanged when the status bar hides.
        if (root != null) root.requestApplyInsets();
    }

    private boolean defaultDiffWrap() {
        return getResources().getConfiguration().orientation != Configuration.ORIENTATION_LANDSCAPE;
    }


    private TextView label(String text, int size, int color) {
        TextView view = new TextView(this);
        view.setText(text);
        view.setTextSize(size);
        view.setTextColor(color);
        view.setPadding(dp(2), dp(5), dp(2), dp(5));
        return view;
    }

    private Button button(String text, Runnable click) {
        Button b = new Button(this);
        b.setText(text);
        b.setAllCaps(false);
        b.setTextColor(FG);
        b.setOnClickListener(v -> click.run());
        return b;
    }

    private ScrollView list(LinearLayout content) {
        ScrollView v = new ScrollView(this);
        v.addView(content);
        root.addView(v, new LinearLayout.LayoutParams(-1, 0, 1));
        return v;
    }

    private LinearLayout column() {
        LinearLayout v = new LinearLayout(this);
        v.setOrientation(LinearLayout.VERTICAL);
        return v;
    }

    private EditText input(String hint, String initial, int type) {
        EditText v = new EditText(this);
        v.setSingleLine(true);
        v.setInputType(type);
        v.setText(initial);
        v.setHint(hint);
        v.setContentDescription(hint);
        v.setTextColor(FG);
        v.setHintTextColor(MUTED);
        v.setSaveEnabled(false);
        return v;
    }

    private void connectScreen(String message) {
        generation++;
        api = null;
        demo = false;
        review = null;
        page(Screen.CONNECT, "Teamy Git", "Read-only review · Teamy Desktop", null);
        LinearLayout form = column();
        list(form);
        form.addView(label("Server address", 15, FG));
        EditText server = input("https://desktop.example.ts.net", address,
                InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_URI);
        form.addView(server);
        form.addView(label("Review token", 15, FG));
        String savedToken = connections.token(address);
        EditText token = input("64-character token", savedToken,
                InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_PASSWORD);
        if (android.os.Build.VERSION.SDK_INT >= 26) {
            token.setImportantForAutofill(View.IMPORTANT_FOR_AUTOFILL_NO);
        }
        form.addView(token);
        CheckBox remember = new CheckBox(this);
        remember.setText("Remember token on this phone");
        remember.setTextColor(FG);
        remember.setChecked(!savedToken.isEmpty());
        remember.setOnCheckedChangeListener((view, checked) -> {
            if (!checked) connections.forgetToken();
        });
        form.addView(remember);
        // Never carry a credential from this form across a server edit.
        server.addTextChangedListener(new TextWatcher() {
            public void beforeTextChanged(CharSequence value, int start, int count, int after) {}
            public void onTextChanged(CharSequence value, int start, int before, int count) {
                token.setText("");
                if (remember.isChecked()) {
                    // Editing the address clears the form, not the previously saved connection.
                    remember.setOnCheckedChangeListener(null);
                    remember.setChecked(false);
                    remember.setOnCheckedChangeListener((view, checked) -> {
                        if (!checked) connections.forgetToken();
                    });
                }
            }
            public void afterTextChanged(Editable value) {}
        });
        TextView status = label(message, 14, RED);
        Button connect = new Button(this);
        connect.setText("Connect");
        connect.setAllCaps(false);
        connect.setTextColor(FG);
        connect.setOnClickListener(v -> {
            ReviewApi candidate;
            final String origin;
            final String enteredToken = token.getText().toString().trim();
            final boolean saveToken = remember.isChecked();
            try {
                origin = ReviewApi.validateOrigin(server.getText().toString()).toString();
                candidate = new ReviewApi(origin, enteredToken);
            } catch (IllegalArgumentException e) {
                status.setText(e.getMessage());
                return;
            }
            address = origin;
            connections.saveAddress(origin);
            connect.setEnabled(false);
            server.setEnabled(false);
            token.setEnabled(false);
            remember.setEnabled(false);
            status.setTextColor(MUTED);
            status.setText("Connecting…");
            fetch(candidate::review, value -> {
                if (!saveToken) {
                    connections.forgetToken();
                } else if (!connections.saveToken(origin, enteredToken)) {
                    Toast.makeText(this, "Connected, but the token could not be saved.", Toast.LENGTH_LONG).show();
                }
                token.setText("");
                api = candidate;
                review = value;
                fileScroll = 0;
                showFiles();
            }, error -> {
                connect.setEnabled(true);
                server.setEnabled(true);
                token.setEnabled(true);
                remember.setEnabled(true);
                status.setTextColor(RED);
                status.setText(error);
            });
        });
        form.addView(connect);
        form.addView(status);
        form.addView(button("Paste connection string", () -> {
            if (!connect.isEnabled()) return;
            ClipboardManager clipboard = getSystemService(ClipboardManager.class);
            ClipData clip = clipboard == null ? null : clipboard.getPrimaryClip();
            CharSequence pasted = clip == null || clip.getItemCount() != 1 ? null : clip.getItemAt(0).getText();
            try {
                String[] details = ReviewApi.parseConnectionString(pasted);
                server.setText(details[0]);
                token.setText(details[1]);
                status.setTextColor(MUTED);
                status.setText("Filled both fields. Check the address, then tap Connect.");
            } catch (IllegalArgumentException invalid) {
                status.setTextColor(RED);
                status.setText(invalid.getMessage());
            }
        }));
        if (!connections.address().isEmpty()) {
            form.addView(button("Forget saved connection", () -> {
                connections.forgetConnection();
                address = "";
                connectScreen("Saved connection removed.");
            }));
        }
        form.addView(label("Keep Tailscale connected. The desktop must be awake, but it can stay locked. Your address is saved; the token is optional. Source files are not saved.", 14, MUTED));
        form.addView(button("Try a sample review offline", () -> {
            generation++;
            demo = true;
            fileScroll = 0;
            review = demoReview();
            showFiles();
        }));
    }

    private void showFiles() {
        if (review == null) { connectScreen(""); return; }
        JSONArray files = review.optJSONArray("files");
        int count = files == null ? 0 : files.length();
        page(Screen.FILES, review.optString("title", "Pinned review"),
                (demo ? "Sample · " : "") + count + " changed files", () -> connectScreen(""));
        LinearLayout entries = column();
        ScrollView scroll = list(entries);
        if (count == 0) entries.addView(label("No changed files.", 15, MUTED));
        for (int i = 0; i < count; i++) {
            JSONObject file = files.optJSONObject(i);
            if (file == null || !file.has("id")) continue;
            int id = file.optInt("id", -1);
            String path = file.optString("path");
            String name = path.substring(path.lastIndexOf('/') + 1);
            String parent = path.substring(0, Math.max(0, path.lastIndexOf('/')));
            TextView item = label(name + "\n" + file.optString("kind", "changed") + " · " + parent, 15, FG);
            item.setMinHeight(dp(57));
            item.setPadding(dp(10), dp(9), dp(10), dp(9));
            item.setBackgroundColor(PANEL);
            item.setFocusable(true);
            LinearLayout.LayoutParams layout = new LinearLayout.LayoutParams(-1, -2);
            layout.bottomMargin = dp(5);
            entries.addView(item, layout);
            item.setOnClickListener(v -> {
                fileScroll = scroll.getScrollY();
                fileId = id;
                backpages.clear();
                showDiff(0);
            });
        }
        scroll.post(() -> scroll.scrollTo(0, fileScroll));
    }

    private void showDiff(int requestedOffset) {
        offset = requestedOffset;
        diffToolbar("File diff", "");
        root.addView(label("Loading…", 14, MUTED));
        int requestFile = fileId;
        if (demo) { renderDiff(demoDiff()); return; }
        ReviewApi activeApi = api;
        if (activeApi == null) { connectScreen("Connect again to continue."); return; }
        fetch(() -> activeApi.diff(requestFile, requestedOffset), this::renderDiff, error -> {
            diffToolbar("Couldn’t load diff", "");
            root.addView(label(error, 14, RED));
            root.addView(button("Retry page", () -> showDiff(requestedOffset)));
        });
    }


    private void renderDiff(JSONObject data) {
        JSONArray rows = data.optJSONArray("rows");
        String path = data.optString("path");
        String name = path.substring(path.lastIndexOf('/') + 1);
        LinearLayout toolbar = diffToolbar(name, path);
        Button smaller = diffAction("A−", "Decrease code text size", 44, toolbar);
        Button larger = diffAction("A+", "Increase code text size", 44, toolbar);
        Button wrapping = diffAction("Wrap", "Line wrap", 52, toolbar);

        int next = data.isNull("next_offset") ? -1 : data.optInt("next_offset", -1);
        final boolean hasPrevious = !backpages.isEmpty(), hasNext = next > offset;
        Button more = diffAction("⋮", "Diff actions", 44, toolbar);
        more.setTextSize(20);

        LinearLayout selectionToolbar = new LinearLayout(this);
        selectionToolbar.setOrientation(LinearLayout.HORIZONTAL);
        selectionToolbar.setGravity(Gravity.CENTER_VERTICAL);
        selectionToolbar.setBackgroundColor(PANEL);
        selectionToolbar.setVisibility(View.GONE);
        root.addView(selectionToolbar, new LinearLayout.LayoutParams(-1, dp(48)));
        Button quitSelection = diffAction("Cancel", "Cancel line selection", 58, selectionToolbar);
        TextView selectionStatus = label("", 13, TEAL);
        selectionStatus.setMaxLines(2);
        selectionStatus.setGravity(Gravity.CENTER_VERTICAL);
        selectionStatus.setAccessibilityLiveRegion(View.ACCESSIBILITY_LIVE_REGION_POLITE);
        selectionToolbar.addView(selectionStatus, new LinearLayout.LayoutParams(0, -1, 1));
        Button copyReference = diffAction("Copy reference", "Copy reference", 102, selectionToolbar);

        LinearLayout lines = column();
        DiffScroll scroll = new DiffScroll();
        scroll.onReadingSwipe = downIntoCode -> {
            if (toolbar.getParent() != root || screen != Screen.DIFF || cancelDiffSelection != null) return;
            int visibility = downIntoCode ? View.GONE : View.VISIBLE;
            if (toolbar.getVisibility() == visibility) return;
            scroll.keepViewportFocus();
            toolbar.setVisibility(visibility);
            setDiffStatusHidden(downIntoCode);
        };
        DiffPan pan = new DiffPan();
        pan.addView(lines, new HorizontalScrollView.LayoutParams(-2, -2));
        scroll.addView(pan, new ScrollView.LayoutParams(-1, -2));
        root.addView(scroll, new LinearLayout.LayoutParams(-1, 0, 1));


        final boolean javaSource = path.toLowerCase(Locale.ROOT).endsWith(".java");
        final ArrayList<DiffStripe> stripes = new ArrayList<>();
        if (rows == null || rows.length() == 0) lines.addView(label("No text rows in this diff.", 15, MUTED));
        JSONArray gaps = data.optJSONArray("gaps");
        ArrayList<ContextGap> contextGaps = new ArrayList<>();
        int rowCount = rows == null ? 0 : rows.length();
        int gapIndex = 0;
        for (int i = 0; i <= rowCount; i++) {
            while (gaps != null && gapIndex < gaps.length()) {
                JSONObject gap = gaps.optJSONObject(gapIndex);
                if (gap == null || gap.optInt("before", -1) < i) { gapIndex++; continue; }
                if (gap.optInt("before") > i) break;
                gapIndex++;
                int id = gap.optInt("id", -1), count = gap.optInt("count", 0);
                if (id < 0 || count <= 0) continue;
                ContextGap control = new ContextGap(id, count);
                contextGaps.add(control);
                lines.addView(control.button, new LinearLayout.LayoutParams(-1, -2));
            }
            JSONObject row = i < rowCount ? rows.optJSONObject(i) : null;
            if (row != null) {
                DiffStripe stripe = makeDiffStripe(row, javaSource);
                stripes.add(stripe);
                lines.addView(stripe.row);
            }
        }

        String reviewTitle = review == null ? "Pinned review" : review.optString("title", "Pinned review");
        DiffSelection selection = new DiffSelection(toolbar, selectionToolbar, selectionStatus,
                copyReference, stripes, reviewTitle, path);
        quitSelection.setOnClickListener(v -> selection.cancel());
        copyReference.setOnClickListener(v -> selection.copy());
        more.setOnClickListener(v -> {
            PopupMenu actions = new PopupMenu(this, more);
            if (!stripes.isEmpty()) actions.getMenu().add(0, 1, 0, "Select lines");
            if (!path.isEmpty()) actions.getMenu().add(0, 2, 1, "Copy file path");
            if (hasPrevious) actions.getMenu().add(0, 3, 2, "Previous page");
            if (hasNext) actions.getMenu().add(0, 4, 3, "Next page");
            actions.setOnMenuItemClickListener(item -> {
                switch (item.getItemId()) {
                    case 1: selection.begin(-1); break;
                    case 2: copyText("File path", path); break;
                    case 3: showDiff(backpages.remove(backpages.size() - 1)); break;
                    case 4: backpages.add(offset); showDiff(next); break;
                    default: return false;
                }
                return true;
            });
            actions.show();
        });

        final boolean[] wraps = {diffWrapOverride != null ? diffWrapOverride : defaultDiffWrap()};
        Runnable applyLayout = () -> {
            int maxWidth = 0;
            if (!stripes.isEmpty()) {
                float numberSp = Math.max(8f, codeSp - 2f);
                TextView sample = stripes.get(0).base;
                sample.setTextSize(numberSp);
                int baseSlots = 0, headSlots = 0;
                for (DiffStripe stripe : stripes) {
                    baseSlots = Math.max(baseSlots, stripe.base.length());
                    headSlots = Math.max(headSlots, stripe.head.length());
                }
                int baseWidth = gutterWidth(sample, baseSlots);
                int headWidth = gutterWidth(sample, headSlots);
                for (DiffStripe stripe : stripes) {
                    setNumberSize(stripe.base, numberSp, baseWidth);
                    setNumberSize(stripe.head, numberSp, headWidth);
                    stripe.sign.setTextSize(codeSp);
                    int signWidth = gutterWidth(stripe.sign, 1);
                    if (stripe.sign.getLayoutParams().width != signWidth) {
                        stripe.sign.getLayoutParams().width = signWidth;
                        stripe.sign.requestLayout();
                    }
                    stripe.code.setTextSize(codeSp);
                    stripe.code.setHorizontallyScrolling(!wraps[0]);
                    if (!wraps[0]) {
                        int codeWidth = (int) Math.ceil(Layout.getDesiredWidth(
                                stripe.code.getText(), stripe.code.getPaint()));
                        int rowWidth = baseWidth + headWidth + signWidth + codeWidth
                                + stripe.code.getPaddingLeft() + stripe.code.getPaddingRight() + 1;
                        maxWidth = Math.max(maxWidth, rowWidth);
                    }
                }
            }
            pan.setContentWidth(maxWidth);
            smaller.setEnabled(codeSp > MIN_CODE_SP);
            larger.setEnabled(codeSp < MAX_CODE_SP);
            wrapping.setSelected(wraps[0]);
            wrapping.setTextColor(wraps[0] ? TEAL : MUTED);
            wrapping.setContentDescription(wraps[0] ? "Line wrap on. Turn line wrap off"
                    : "Line wrap off. Turn line wrap on");
        };

        int requestFile = fileId;
        ReviewApi activeApi = api;
        boolean demoPage = demo;
        for (ContextGap gap : contextGaps) {
            gap.button.setOnClickListener(v -> {
                if (cancelDiffSelection != null) return;
                gap.button.setEnabled(false);
                gap.button.setText("Loading context…");
                int requested = generation;
                executor.submit(() -> {
                    try {
                        JSONObject reply = demoPage ? demoContext() : activeApi.context(requestFile, gap.id, gap.loaded);
                        JSONArray revealed = reply.getJSONArray("rows");
                        int received = revealed.length(), through = gap.loaded + received;
                        int nextContext = reply.optInt("next_offset", -1);
                        if (received == 0 || through > gap.total
                                || (through < gap.total ? nextContext != through : nextContext != -1)) {
                            throw new JSONException("Invalid context page");
                        }
                        for (int i = 0; i < received; i++) {
                            JSONObject row = revealed.getJSONObject(i);
                            if (!"context".equals(row.optString("kind"))
                                    || lineNumber(row, "base_line") == null || lineNumber(row, "head_line") == null) {
                                throw new JSONException("Expected unchanged lines");
                            }
                        }
                        runOnUiThread(() -> {
                            if (requested != generation || gap.button.getParent() != lines) return;
                            if (cancelDiffSelection != null) { gap.reset(); return; }
                            int child = lines.indexOfChild(gap.button);
                            int index = 0;
                            while (index < stripes.size() && lines.indexOfChild(stripes.get(index).row) < child) index++;
                            DiffStripe firstRevealed = null;
                            for (int i = 0; i < received; i++) {
                                DiffStripe stripe = makeDiffStripe(revealed.optJSONObject(i), javaSource);
                                lines.addView(stripe.row, child++);
                                stripes.add(index++, stripe);
                                selection.bind(stripe);
                                if (firstRevealed == null) firstRevealed = stripe;
                            }
                            gap.loaded = through;
                            if (through == gap.total) {
                                boolean focused = gap.button.hasFocus();
                                lines.removeView(gap.button);
                                if (focused && firstRevealed != null) firstRevealed.gutter.requestFocus();
                            } else gap.reset();
                            applyLayout.run();
                        });
                    } catch (Exception error) {
                        runOnUiThread(() -> {
                            if (requested != generation || gap.button.getParent() != lines) return;
                            gap.reset();
                            Toast.makeText(this, failureMessage(error), Toast.LENGTH_SHORT).show();
                        });
                    }
                });
            });
        }

        Consumer<Float> resizeCode = requested -> {
            float size = Math.max(MIN_CODE_SP, Math.min(MAX_CODE_SP, Math.round(requested * 2f) / 2f));
            if (size == codeSp) return;
            scroll.rememberReadingPosition(lines);
            codeSp = size;
            applyLayout.run();
        };
        scroll.onZoom = resizeCode;
        smaller.setOnClickListener(v -> resizeCode.accept(codeSp - 1f));
        larger.setOnClickListener(v -> resizeCode.accept(codeSp + 1f));
        wrapping.setOnClickListener(v -> {
            scroll.rememberReadingPosition(lines);
            wraps[0] = !wraps[0];
            diffWrapOverride = wraps[0];
            applyLayout.run();
        });
        refreshDiffOrientation = () -> {
            if (diffWrapOverride == null && wraps[0] != defaultDiffWrap()) {
                scroll.rememberReadingPosition(lines);
                wraps[0] = defaultDiffWrap();
                applyLayout.run();
            }
        };
        applyLayout.run();
    }

    private final class ContextGap {
        final int id, total;
        final Button button;
        int loaded;

        ContextGap(int id, int total) {
            this.id = id;
            this.total = total;
            button = button("", () -> {});
            button.setGravity(Gravity.START | Gravity.CENTER_VERTICAL);
            button.setMinHeight(dp(48));
            button.setPadding(dp(12), 0, dp(12), 0);
            reset();
        }

        void reset() {
            int remaining = total - loaded;
            button.setText("↕  " + remaining + (remaining == 1 ? " unchanged line hidden" : " unchanged lines hidden"));
            button.setContentDescription(remaining + (remaining == 1 ? " unchanged line hidden" : " unchanged lines hidden")
                    + ". Tap to expand.");
            button.setEnabled(true);
        }
    }

    private DiffStripe makeDiffStripe(JSONObject row, boolean javaSource) {
        LinearLayout stripe = new LinearLayout(this);
        stripe.setOrientation(LinearLayout.HORIZONTAL);
        stripe.setGravity(Gravity.TOP);
        String kind = row.optString("kind");
        boolean added = "added".equals(kind), deleted = "deleted".equals(kind);
        int normal = added ? 0xff17352d : deleted ? 0xff41252e : PANEL;
        stripe.setBackgroundColor(normal);
        TextView baseNumber = diffLabel(number(row, "base_line"), MUTED);
        TextView headNumber = diffLabel(number(row, "head_line"), MUTED);
        baseNumber.setGravity(Gravity.END | Gravity.TOP);
        headNumber.setGravity(Gravity.END | Gravity.TOP);
        LinearLayout gutter = new LinearLayout(this);
        gutter.setOrientation(LinearLayout.HORIZONTAL);
        gutter.setGravity(Gravity.TOP);
        gutter.addView(baseNumber, new LinearLayout.LayoutParams(-2, -2));
        gutter.addView(headNumber, new LinearLayout.LayoutParams(-2, -2));
        TextView sign = diffLabel(added ? "+" : deleted ? "−" : " ", added ? TEAL : deleted ? RED : MUTED);
        gutter.addView(sign, new LinearLayout.LayoutParams(-2, -2));
        stripe.addView(gutter, new LinearLayout.LayoutParams(-2, -2));
        String raw = row.optString("text");
        String displayed = raw.replace("\t", "    ");
        TextView code = diffLabel(javaSource ? JavaSyntax.highlight(displayed) : displayed, FG);
        code.setTextIsSelectable(true);
        stripe.addView(code, new LinearLayout.LayoutParams(0, -2, 1));
        int selected = added ? 0xff255448 : deleted ? 0xff642e43 : 0xff304b58;
        DiffReference.Line metadata = new DiffReference.Line(kind,
                lineNumber(row, "base_line"), lineNumber(row, "head_line"), raw);
        return new DiffStripe(stripe, gutter, baseNumber, headNumber, sign, code, metadata, normal, selected);
    }

    /** Measure every row against one shared viewport so a horizontal swipe moves the whole diff. */
    private final class DiffPan extends HorizontalScrollView {
        private int contentWidth, measuredContentWidth;

        DiffPan() {
            super(MainActivity.this);
            setHorizontalScrollBarEnabled(true);
            setOverScrollMode(View.OVER_SCROLL_IF_CONTENT_SCROLLS);
        }

        void setContentWidth(int width) {
            if (contentWidth == width) return;
            contentWidth = width;
            if (width == 0) scrollTo(0, 0);
            requestLayout();
        }

        @Override protected void onMeasure(int widthMeasureSpec, int heightMeasureSpec) {
            measuredContentWidth = Math.max(contentWidth, MeasureSpec.getSize(widthMeasureSpec)
                    - getPaddingLeft() - getPaddingRight());
            super.onMeasure(widthMeasureSpec, heightMeasureSpec);
        }

        @Override protected void measureChild(View child, int parentWidthMeasureSpec, int parentHeightMeasureSpec) {
            int height = getChildMeasureSpec(parentHeightMeasureSpec, getPaddingTop() + getPaddingBottom(),
                    child.getLayoutParams().height);
            child.measure(MeasureSpec.makeMeasureSpec(measuredContentWidth, MeasureSpec.EXACTLY), height);
        }

        @Override protected void measureChildWithMargins(View child, int parentWidthMeasureSpec, int widthUsed,
                int parentHeightMeasureSpec, int heightUsed) {
            MarginLayoutParams params = (MarginLayoutParams) child.getLayoutParams();
            int height = getChildMeasureSpec(parentHeightMeasureSpec,
                    getPaddingTop() + getPaddingBottom() + params.topMargin + params.bottomMargin + heightUsed,
                    params.height);
            child.measure(MeasureSpec.makeMeasureSpec(measuredContentWidth, MeasureSpec.EXACTLY), height);
        }
    }


    private TextView diffLabel(CharSequence text, int color) {
        TextView view = new TextView(this);
        view.setText(text);
        view.setTypeface(Typeface.MONOSPACE);
        view.setTextColor(color);
        view.setIncludeFontPadding(false);
        view.setPadding(dp(2), dp(2), dp(2), dp(2));
        return view;
    }

    private int gutterWidth(TextView view, int digits) {
        if (digits == 0) return 0;
        return (int) Math.ceil(view.getPaint().measureText("0") * digits)
                + view.getPaddingLeft() + view.getPaddingRight() + 1;
    }

    private static void setNumberSize(TextView view, float size, int width) {
        view.setTextSize(size);
        view.setVisibility(width == 0 ? View.GONE : View.VISIBLE);
        if (view.getLayoutParams().width != width) {
            view.getLayoutParams().width = width;
            view.requestLayout();
        }
    }

    private static final class DiffStripe {
        final LinearLayout row, gutter;
        final TextView base, head, sign, code;
        final DiffReference.Line source;
        final int normalColor, selectedColor;

        DiffStripe(LinearLayout row, LinearLayout gutter, TextView base, TextView head,
                TextView sign, TextView code, DiffReference.Line source, int normalColor, int selectedColor) {
            this.row = row;
            this.gutter = gutter;
            this.base = base;
            this.head = head;
            this.sign = sign;
            this.code = code;
            this.source = source;
            this.normalColor = normalColor;
            this.selectedColor = selectedColor;
        }
    }

    /** A row range never outlives the rendered page. Ordinary text selection is available outside this mode. */
    private final class DiffSelection {
        private final LinearLayout normalToolbar, selectionToolbar;
        private final TextView status;
        private final Button copy;
        private final ArrayList<DiffStripe> stripes;
        private final String reviewTitle, path;
        private boolean active;
        private int first = -1, last = -1;

        DiffSelection(LinearLayout normalToolbar, LinearLayout selectionToolbar, TextView status,
                Button copy, ArrayList<DiffStripe> stripes, String reviewTitle, String path) {
            this.normalToolbar = normalToolbar;
            this.selectionToolbar = selectionToolbar;
            this.status = status;
            this.copy = copy;
            this.stripes = stripes;
            this.reviewTitle = reviewTitle;
            this.path = path;
            for (DiffStripe stripe : stripes) bind(stripe);
        }

        void bind(DiffStripe stripe) {
            stripe.gutter.setFocusable(true);
            stripe.gutter.setContentDescription(DiffReference.rowLabel(stripe.source)
                    + ". Long press to begin selecting lines.");
            stripe.gutter.setOnLongClickListener(v -> {
                if (!active) begin(stripes.indexOf(stripe));
                return true;
            });
        }

        void begin(int index) {
            active = true;
            first = last = index;
            cancelDiffSelection = this::cancel;
            normalToolbar.setVisibility(View.GONE);
            selectionToolbar.setVisibility(View.VISIBLE);
            setDiffStatusHidden(false);
            for (int i = 0; i < stripes.size(); i++) {
                final int row = i;
                DiffStripe stripe = stripes.get(i);
                stripe.code.setTextIsSelectable(false);
                stripe.code.setClickable(false);
                stripe.code.setLongClickable(false);
                stripe.code.setImportantForAccessibility(View.IMPORTANT_FOR_ACCESSIBILITY_NO);
                stripe.gutter.setLongClickable(false);
                stripe.gutter.setClickable(false);
                stripe.gutter.setFocusable(false);
                stripe.gutter.setImportantForAccessibility(View.IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS);
                stripe.row.setImportantForAccessibility(View.IMPORTANT_FOR_ACCESSIBILITY_YES);
                stripe.row.setFocusable(true);
                stripe.row.setOnClickListener(v -> choose(row));
            }
            update();
        }

        private void choose(int row) {
            if (first < 0) first = row;
            last = row;
            update();
        }

        private void update() {
            int lo = Math.min(first, last), hi = Math.max(first, last);
            copy.setEnabled(first >= 0);
            if (first < 0) status.setText("Tap first line · this page");
            else if (lo == hi) status.setText("1 line · tap last line or copy");
            else status.setText((hi - lo + 1) + " lines · this page");
            for (int i = 0; i < stripes.size(); i++) {
                DiffStripe stripe = stripes.get(i);
                boolean selected = first >= 0 && i >= lo && i <= hi;
                stripe.row.setSelected(selected);
                stripe.row.setBackgroundColor(selected ? stripe.selectedColor : stripe.normalColor);
                String code = stripe.source.text.trim();
                if (code.length() > 160) code = code.substring(0, 159) + "…";
                stripe.row.setContentDescription(DiffReference.rowLabel(stripe.source)
                        + (selected ? ". Selected. " : ". ") + code);
            }
        }

        void copy() {
            if (!active || first < 0) return;
            ArrayList<DiffReference.Line> selected = new ArrayList<>();
            for (int i = Math.min(first, last); i <= Math.max(first, last); i++) {
                selected.add(stripes.get(i).source);
            }
            copyText("Diff reference", DiffReference.markdown(reviewTitle, path, selected));
            cancel();
        }

        void cancel() {
            if (!active) return;
            active = false;
            cancelDiffSelection = null;
            selectionToolbar.setVisibility(View.GONE);
            normalToolbar.setVisibility(View.VISIBLE);
            for (DiffStripe stripe : stripes) {
                stripe.row.setSelected(false);
                stripe.row.setBackgroundColor(stripe.normalColor);
                stripe.row.setOnClickListener(null);
                stripe.row.setClickable(false);
                stripe.row.setFocusable(false);
                stripe.row.setContentDescription(null);
                stripe.row.setImportantForAccessibility(View.IMPORTANT_FOR_ACCESSIBILITY_AUTO);
                stripe.gutter.setImportantForAccessibility(View.IMPORTANT_FOR_ACCESSIBILITY_AUTO);
                stripe.gutter.setLongClickable(true);
                stripe.gutter.setFocusable(true);
                stripe.code.setImportantForAccessibility(View.IMPORTANT_FOR_ACCESSIBILITY_AUTO);
                stripe.code.setTextIsSelectable(true);
            }
        }
    }

    private void copyText(String label, String value) {
        ClipboardManager manager = getSystemService(ClipboardManager.class);
        if (manager == null) {
            Toast.makeText(this, "Clipboard unavailable", Toast.LENGTH_SHORT).show();
            return;
        }
        ClipData clip = ClipData.newPlainText(label, value);
        PersistableBundle metadata = new PersistableBundle();
        // Suppress Android's clipboard preview (the review may contain private source).
        metadata.putBoolean("android.content.extra.IS_SENSITIVE", true);
        clip.getDescription().setExtras(metadata);
        manager.setPrimaryClip(clip);
        if (android.os.Build.VERSION.SDK_INT < 33) {
            Toast.makeText(this, label + " copied", Toast.LENGTH_SHORT).show();
        }
    }


    private final class DiffScroll extends ScrollView {
        private final ScaleGestureDetector scale;
        private boolean pinching;
        private float pinchSize;
        private View anchor;
        private float anchorFraction;
        private float gestureStartX, gestureStartY;
        private boolean chromeGestureEligible;
        private Boolean chromeDirection, pendingChromeDirection;
        private final int[] viewportPosition = new int[2];
        private int lastViewportTop = -1;
        Consumer<Boolean> onReadingSwipe;
        private final Runnable applyReadingChrome = () -> {
            Boolean direction = pendingChromeDirection;
            pendingChromeDirection = null;
            if (direction != null && onReadingSwipe != null) onReadingSwipe.accept(direction);
        };
        Consumer<Float> onZoom;

        DiffScroll() {
            super(MainActivity.this);
            setFocusableInTouchMode(true);
            scale = new ScaleGestureDetector(MainActivity.this, new ScaleGestureDetector.SimpleOnScaleGestureListener() {
                @Override public boolean onScaleBegin(ScaleGestureDetector detector) {
                    pinchSize = codeSp;
                    return true;
                }

                @Override public boolean onScale(ScaleGestureDetector detector) {
                    float requested = pinchSize * detector.getScaleFactor();
                    pinchSize = Math.max(MIN_CODE_SP, Math.min(MAX_CODE_SP, requested));
                    if (onZoom != null) onZoom.accept(pinchSize);
                    return true;
                }
            });
            scale.setQuickScaleEnabled(false);
            scale.setStylusScaleEnabled(false);
        }

        @Override public boolean dispatchTouchEvent(MotionEvent event) {
            int action = event.getActionMasked();
            if (action == MotionEvent.ACTION_DOWN) {
                gestureStartX = event.getRawX();
                gestureStartY = event.getRawY();
                chromeGestureEligible = true;
                chromeDirection = pendingChromeDirection = null;
                removeCallbacks(applyReadingChrome);
            } else if (action == MotionEvent.ACTION_POINTER_DOWN
                    || action == MotionEvent.ACTION_UP || action == MotionEvent.ACTION_CANCEL) {
                chromeGestureEligible = false;
                if (action != MotionEvent.ACTION_UP) chromeDirection = null;
            } else if (action == MotionEvent.ACTION_MOVE && chromeGestureEligible
                    && !pinching && event.getPointerCount() == 1) {
                float dx = Math.abs(event.getRawX() - gestureStartX);
                float dy = gestureStartY - event.getRawY();
                if (dx >= dp(16) && dx > Math.abs(dy)) chromeGestureEligible = false;
                else if (Math.abs(dy) >= dp(28)) {
                    chromeGestureEligible = false;
                    chromeDirection = dy > 0;
                }
            }
            if (action == MotionEvent.ACTION_POINTER_DOWN && !pinching) {
                pinching = true;
                MotionEvent cancel = MotionEvent.obtain(event);
                cancel.setAction(MotionEvent.ACTION_CANCEL);
                super.dispatchTouchEvent(cancel);
                cancel.recycle();
            }
            scale.onTouchEvent(event);
            if (pinching) {
                if (action == MotionEvent.ACTION_UP || action == MotionEvent.ACTION_CANCEL) pinching = false;
                return true;
            }
            boolean handled = super.dispatchTouchEvent(event);
            if (action == MotionEvent.ACTION_UP && chromeDirection != null) {
                // Moving the viewport during a drag changes the coordinate system
                // ScrollView uses for its next touch sample.
                pendingChromeDirection = chromeDirection;
                chromeDirection = null;
                deferReadingChrome();
            }
            // A deliberate swipe still works in a short diff that fits without scrolling.
            return handled || action == MotionEvent.ACTION_DOWN || action == MotionEvent.ACTION_MOVE;
        }

        void keepViewportFocus() {
            if (getScrollY() == 0) return;
            View child = findFocus();
            if (child == null || child == this) return;
            android.graphics.Rect bounds = new android.graphics.Rect();
            child.getDrawingRect(bounds);
            offsetDescendantRectToMyCoords(child, bounds);
            if (bounds.bottom > getScrollY() && bounds.top < getScrollY() + getHeight()) return;
            // A previously selected TextView can retain input focus offscreen.
            // On relayout ScrollView tries to reveal it, skipping the current hunk.
            int focusPolicy = getDescendantFocusability();
            setDescendantFocusability(ViewGroup.FOCUS_BEFORE_DESCENDANTS);
            try { requestFocus(); } finally { setDescendantFocusability(focusPolicy); }
        }

        private void deferReadingChrome() {
            removeCallbacks(applyReadingChrome);
            postDelayed(applyReadingChrome, 90);
        }

        @Override protected void onScrollChanged(int x, int y, int oldX, int oldY) {
            super.onScrollChanged(x, y, oldX, oldY);
            // Let a fling finish as well; its next animation frame would overwrite
            // the scroll adjustment made when the toolbar changes the viewport.
            if (pendingChromeDirection != null && y != oldY) deferReadingChrome();
        }

        @Override protected void onDetachedFromWindow() {
            pendingChromeDirection = null;
            removeCallbacks(applyReadingChrome);
            super.onDetachedFromWindow();
        }

        void rememberReadingPosition(LinearLayout lines) {
            if (anchor != null) return; // Keep the same anchor until the pending layout runs.
            int top = getScrollY();
            for (int i = 0; i < lines.getChildCount(); i++) {
                View row = lines.getChildAt(i);
                if (row.getBottom() <= top || row.getHeight() == 0) continue;
                anchor = row;
                anchorFraction = Math.max(0f, (top - row.getTop()) / (float) row.getHeight());
                break;
            }
        }

        @Override protected void onLayout(boolean changed, int left, int top, int right, int bottom) {
            int before = getScrollY();
            super.onLayout(changed, left, top, right, bottom);
            getLocationOnScreen(viewportPosition);
            int viewportTop = viewportPosition[1];
            if (anchor != null) {
                scrollTo(0, anchor.getTop() + Math.round(anchorFraction * anchor.getHeight()));
                anchor = null;
            } else if (before > 0 && lastViewportTop >= 0 && viewportTop != lastViewportTop) {
                // Keep the same code at the same screen pixel when the toolbar
                // and status inset arrive in separate layout passes. Clamp only
                // at the ends of the document, where there is no more context.
                scrollTo(getScrollX(), before + viewportTop - lastViewportTop);
            }
            lastViewportTop = viewportTop;
        }
    }


    private static String number(JSONObject row, String field) {
        return row.isNull(field) ? "" : row.optString(field, "");
    }

    private static Long lineNumber(JSONObject row, String field) {
        if (row.isNull(field)) return null;
        long number = row.optLong(field, -1);
        return number > 0 ? number : null;
    }

    private interface Success { void use(JSONObject value); }
    private interface Failure { void use(String message); }

    private void fetch(Callable<JSONObject> work, Success success, Failure failure) {
        int requested = ++generation;
        executor.submit(() -> {
            try {
                JSONObject response = work.call();
                runOnUiThread(() -> { if (requested == generation) success.use(response); });
            } catch (Exception error) {
                String message = failureMessage(error);
                runOnUiThread(() -> { if (requested == generation) failure.use(message); });
            }
        });
    }

    private static String failureMessage(Exception error) {
        if (error instanceof UnknownHostException) return "Couldn’t resolve the desktop address. Check Tailscale and the server name.";
        if (error instanceof ConnectException || error instanceof SocketTimeoutException) return "Couldn’t reach Teamy Desktop. Check that it’s awake and the review service is running.";
        if (error instanceof SSLException) return "Couldn’t verify the desktop’s HTTPS certificate.";
        if (error instanceof JSONException) return "The desktop returned an unreadable review.";
        if (error instanceof IOException && error.getMessage() != null
                && (error.getMessage().startsWith("Desktop rejected") || error.getMessage().startsWith("Desktop returned"))) return error.getMessage();
        return "Can’t load this review right now.";
    }

    private JSONObject demoReview() {
        return json("{\"title\":\"Sample review\",\"files\":[{\"id\":0,\"path\":\"examples/Manager.java\",\"kind\":\"modified\"}]}");
    }

    private JSONObject demoDiff() {
        return json("{\"path\":\"examples/Manager.java\",\"rows\":["
                + "{\"kind\":\"context\",\"base_line\":15,\"head_line\":17,\"text\":\"static final int DEFAULT_LIMIT = 32;\"},"
                + "{\"kind\":\"context\",\"base_line\":27,\"head_line\":29,\"text\":\"    int index\"},"
                + "{\"kind\":\"context\",\"base_line\":28,\"head_line\":30,\"text\":\") {\"},"
                + "{\"kind\":\"deleted\",\"base_line\":29,\"head_line\":null,\"text\":\"    Duration sample = history[index];\"},"
                + "{\"kind\":\"added\",\"base_line\":null,\"head_line\":31,\"text\":\"    Duration sample = tickTimeOrZero(history[index]); // A deliberately long source line for checking horizontal scrolling: this end marker should stay reachable. END OF LONG LINE\"}],"
                + "\"gaps\":[{\"id\":0,\"before\":1,\"count\":11}],\"next_offset\":null}");
    }

    private JSONObject demoContext() throws JSONException {
        JSONArray rows = new JSONArray();
        for (int i = 0; i < 11; i++) {
            String text = i == 10 ? "static void handle(" : i == 0 || i == 9 ? "" : "// Sample context " + i;
            rows.put(new JSONObject().put("kind", "context").put("base_line", 16 + i)
                    .put("head_line", 18 + i).put("text", text));
        }
        return new JSONObject().put("rows", rows).put("next_offset", JSONObject.NULL);
    }

    private static JSONObject json(String text) {
        try { return new JSONObject(text); }
        catch (JSONException error) { throw new AssertionError(error); }
    }
}
