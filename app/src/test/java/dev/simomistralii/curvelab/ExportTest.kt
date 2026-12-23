package dev.simomistralii.curvelab

import androidx.test.core.app.ApplicationProvider
import dev.simomistralii.curvelab.data.RunHistory
import dev.simomistralii.curvelab.data.RunRecord
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

/**
 * The CSV a run leaves the app as. It is the form anything else reads, so its
 * shape is worth a test: a column that moves silently breaks whatever is
 * plotting it.
 */
@RunWith(RobolectricTestRunner::class)
class ExportTest {

    private fun history() = RunHistory(ApplicationProvider.getApplicationContext())

    private fun run(found: Long?) = RunRecord(
        id = "r1", at = 1_700_000_000_000L, kind = "bsgs", bits = 24, order = 16777259L,
        ops = 4479L, elapsedMs = 260L, found = found, tableSize = 4097,
        effort = "Normal", capped = found == null,
    )

    @Test fun csvCarriesItsCaveatAndItsColumns() {
        val lines = history().exportCsv(listOf(run(4242))).trimEnd().lines()
        assertTrue(lines[0].startsWith("#"))
        assertTrue(lines[0].contains("8 to 63 bits"))
        assertEquals(
            "at_unix_ms,kind,bits,curve_order,ops,elapsed_ms,ops_per_second,found,table_size,effort,capped",
            lines[1]
        )
        assertEquals(3, lines.size)
        val cells = lines[2].split(",")
        assertEquals(11, cells.size)
        assertEquals("bsgs", cells[1])
        assertEquals("24", cells[2])
        assertEquals("4479", cells[4])
        // 4479 ops in 260 ms, printed with a point whatever the phone's locale is.
        assertEquals("17226.9", cells[6])
        assertEquals("4242", cells[7])
        assertEquals("false", cells[10])
    }

    @Test fun anUnansweredRunLeavesTheAnswerEmptyRatherThanZero() {
        val cells = history().exportCsv(listOf(run(null))).trimEnd().lines()[2].split(",")
        assertEquals("", cells[7])
        assertEquals("true", cells[10])
    }

    @Test fun noRunsStillGivesTheHeader() {
        val lines = history().exportCsv(emptyList()).trimEnd().lines()
        assertEquals(2, lines.size)
    }
}
