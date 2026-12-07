/* SPDX-License-Identifier: GPL-3.0-or-later */
package io.github.boburning.rabbitden.smokedriver

import android.content.Intent
import android.content.pm.PackageManager
import android.os.ParcelFileDescriptor
import android.os.SystemClock
import android.view.KeyEvent
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import androidx.test.uiautomator.By
import androidx.test.uiautomator.SearchCondition
import androidx.test.uiautomator.Searchable
import androidx.test.uiautomator.UiDevice
import androidx.test.uiautomator.UiObject2
import androidx.test.uiautomator.Until
import java.util.regex.Pattern
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TestWatcher
import org.junit.runner.Description
import org.junit.runner.RunWith

/** One standard instrumentation test per host action; product scenarios stay in the host scripts. */
@RunWith(AndroidJUnit4::class)
class SmokeControls {
    private val instrumentation = InstrumentationRegistry.getInstrumentation()
    private val arguments = InstrumentationRegistry.getArguments()
    private val device = UiDevice.getInstance(instrumentation)
    private val appPackage = requireNotNull(arguments.getString("appPackage"))
    private val label = requireNotNull(arguments.getString("label"))
    private val timeoutMs = arguments.getString("timeoutMs", "15000").toLong()
    private val pickerPackage by lazy {
        val picker = Intent(Intent.ACTION_OPEN_DOCUMENT_TREE)
        requireNotNull(
            instrumentation.targetContext.packageManager.resolveActivity(picker, PackageManager.MATCH_DEFAULT_ONLY),
        ) { "Android did not resolve the system folder picker" }.activityInfo.packageName
    }

    @get:Rule
    val failureEvidence = object : TestWatcher() {
        private val hierarchy = instrumentation.targetContext.getFileStreamPath("control-window.xml")

        override fun starting(description: Description) {
            hierarchy.delete()
        }

        override fun failed(error: Throwable, description: Description) {
            try {
                device.dumpWindowHierarchy(hierarchy)
            } catch (diagnosticError: Exception) {
                error.addSuppressed(diagnosticError)
            }
        }
    }

    @Test
    fun findControl() {
        awaitControl(selectedPackage())
    }

    @Test
    fun tapControl() {
        awaitControl(selectedPackage()).click()
    }

    @Test
    fun setTextControl() {
        val packageName = selectedPackage()
        val control = device.wait(object : SearchCondition<UiObject2>() {
            override fun apply(searchable: Searchable): UiObject2? {
                if (device.currentPackageName != packageName) return null
                val editors = searchable.findObjects(By.pkg(packageName).clazz("android.widget.EditText"))
                    .filter { !it.visibleBounds.isEmpty }
                check(editors.size <= 1) { "Ambiguous visible text field '$label' in $packageName" }
                return editors.singleOrNull()
            }
        }, timeoutMs) ?: throw AssertionError("Expected text field '$label' in $packageName")
        val value = requireNotNull(arguments.getString("value"))
        control.text = value
        // A WebView reports text on a refreshed virtual accessibility node.
        val updatedField = By.pkg(packageName).clazz("android.widget.EditText").text(value)
        assertTrue(
            "The text field '$label' did not report the entered value in $packageName",
            device.wait(Until.hasObject(updatedField), timeoutMs),
        )
    }

    @Test
    fun activateWithKeyboard() {
        // The fixture deliberately gives its Choose folder button initial keyboard focus.
        assertTrue("Expected keyboard focus on $label", awaitControl(appPackage).isFocused)
        assertTrue("Android did not accept Enter", device.pressKeyCode(KeyEvent.KEYCODE_ENTER))
    }

    @Test
    fun stopProductionPickerCaller() {
        // Stay in one instrumentation invocation so the emulator does not have to
        // keep the WebView process alive through host-side picker navigation.
        require(appPackage == "io.github.boburning.rabbitden")
        val pid = device.executeShellCommand("pidof $appPackage").trim()
        require(pid.matches(Regex("[0-9]+"))) { "Expected a running Library process" }
        awaitControl(appPackage).click()
        // A visible picker can precede Android saving the activities behind it.
        val deadline = SystemClock.elapsedRealtime() + timeoutMs
        val savedTask = device.wait(object : SearchCondition<String>() {
            override fun apply(searchable: Searchable): String? {
                if (device.currentPackageName != pickerPackage || !searchable.hasObject(By.pkg(pickerPackage))) {
                    return null
                }
                val remainingMs = deadline - SystemClock.elapsedRealtime()
                if (remainingMs <= 0) return null
                val history = device.executeShellCommand("dumpsys -T $remainingMs activity -a activities")
                return restorablePickerTask(history)?.takeIf { SystemClock.elapsedRealtime() < deadline }
            }
        }, timeoutMs) ?: throw AssertionError("The system picker did not open with saved state for its stopped caller")
        assertEquals(pickerPackage, device.currentPackageName)
        println("Android saved the stopped Library and picker caller in task $savedTask before the process stop")
        // run-as restricts the signal to the debuggable app's own UID. SIGKILL
        // leaves Android's task and result routing intact, unlike force-stop.
        val (stdout, stdin) = instrumentation.uiAutomation.executeShellCommandRw("sh")
        val stopped = ParcelFileDescriptor.AutoCloseInputStream(stdout).bufferedReader().use { reply ->
            ParcelFileDescriptor.AutoCloseOutputStream(stdin).bufferedWriter().use { script ->
                script.write("run-as $appPackage kill -9 $pid 2>&1 && echo stopped\n")
            }
            reply.readText().trim()
        }
        assertEquals("Could not signal the original Library process", "stopped", stopped)
        assertTrue(
            "The Library process survived while the picker was open",
            device.wait(object : SearchCondition<Boolean>() {
                override fun apply(searchable: Searchable): Boolean =
                    device.executeShellCommand("pidof $appPackage").isBlank()
            }, timeoutMs),
        )
        assertEquals(pickerPackage, device.currentPackageName)
        println("Stopped Library PID $pid while the system picker remained visible")
    }

    private fun restorablePickerTask(history: String): String? {
        val activityHeader = Regex(
            """(?m)^[ \t]*\* Hist[ \t]+#\d+:[ \t]+ActivityRecord\{[^\r\n]*? u\d+ (\S+) (t\d+)\b[^\r\n]*""",
        )
        val saved = Regex("""(?m)^[ \t]*mHaveState=true mIcicle=(?!null\b)\S+""")
        val stopped = Regex("""(?m)^[ \t]*state=STOPPED\b[^\r\n]*\bfinishing=false\b""")
        val records = activityHeader.findAll(history).toList()
        val restorable = records.mapIndexedNotNull { index, header ->
            val end = records.getOrNull(index + 1)?.range?.first ?: history.length
            val details = history.substring(header.range.last + 1, end)
            if (saved.containsMatchIn(details) && stopped.containsMatchIn(details)) {
                header.groupValues[1] to header.groupValues[2]
            } else {
                null
            }
        }
        val caller = restorable.singleOrNull { it.first == "$appPackage/.androidlibrary.FolderPickerActivity" }
        val library = restorable.singleOrNull { it.first == "$appPackage/.MainActivity" }
        return caller?.second?.takeIf { it == library?.second }
    }

    @Test
    fun cancelFolderPicker() {
        assertTrue("The folder picker is not open", device.wait(Until.hasObject(By.pkg(pickerPackage)), timeoutMs))
        repeat(5) {
            // Back may move up one folder. Never send it to the app after the picker closes.
            if (device.currentPackageName == pickerPackage) {
                // UI Automator 2.4.1's boolean reports a 1 s accessibility-event wait.
                // Verify cancellation below, including after activity recreation.
                device.pressBack()
            }
            if (device.wait(Until.gone(By.pkg(pickerPackage)), 1000)) {
                awaitControl(appPackage)
                return
            }
        }
        throw AssertionError("The system folder picker did not cancel")
    }

    private fun selectedPackage(): String = when (arguments.getString("scope", "app")) {
        "app" -> appPackage
        "picker" -> pickerPackage
        else -> error("Unknown control scope")
    }

    private fun awaitControl(packageName: String): UiObject2 {
        val literal = Pattern.quote(label)
        val expression = when (arguments.getString("match", "exact")) {
            "exact" -> literal
            "contains" -> ".*$literal.*"
            else -> error("Unknown label match mode")
        }
        val pattern = Pattern.compile(expression, Pattern.CASE_INSENSITIVE or Pattern.UNICODE_CASE or Pattern.DOTALL)
        // UI Automator owns polling and visible object interaction. The condition only joins
        // text/content-description selectors and restricts them to the expected foreground app.
        val control = device.wait(object : SearchCondition<UiObject2>() {
            override fun apply(searchable: Searchable): UiObject2? {
                if (device.currentPackageName != packageName) return null
                val matches = (
                    searchable.findObjects(By.pkg(packageName).text(pattern)) +
                        searchable.findObjects(By.pkg(packageName).desc(pattern))
                    ).filter { !it.visibleBounds.isEmpty }.distinct()
                check(matches.size <= 1) { "Ambiguous visible control '$label' in $packageName" }
                return matches.singleOrNull()
            }
        }, timeoutMs)
        return control ?: throw AssertionError(
            "Expected '$label' in $packageName; foreground=${device.currentPackageName}",
        )
    }
}
