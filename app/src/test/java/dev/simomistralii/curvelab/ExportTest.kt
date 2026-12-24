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
        assertTrue(lines[0].contains("the whole group"))
        assertTrue(lines[0].contains("secp256k1"))
        assertEquals(
            "at_unix_ms,curve,kind,bits,curve_order,ops,elapsed_ms,ops_per_second,found,table_size,effort,capped",
            lines[1]
        )
        assertEquals(3, lines.size)
        val cells = lines[2].split(",")
        assertEquals(12, cells.size)
        assertEquals("toy", cells[1])
        assertEquals("bsgs", cells[2])
        assertEquals("24", cells[3])
        assertEquals("4479", cells[5])
        // 4479 ops in 260 ms, printed with a point whatever the phone's locale is.
        assertEquals("17226.9", cells[7])
        assertEquals("4242", cells[8])
        assertEquals("false", cells[11])
    }

    @Test fun aRunOnTheRealCurveCarriesItsNameAndIts256BitAnswer() {
        val key = "00000000000000000000000000000000000000000000000000000000000f4241"
        val row = history().exportCsv(listOf(
            run(null).copy(curve = "secp256k1", bits = 20, order = 0L, foundHex = key, capped = false)
        )).trimEnd().lines()[2].split(",")
        assertEquals("secp256k1", row[1])
        assertEquals("20", row[3])
        // The answer is the hex key: no Long holds it, and an empty cell would
        // read as a search that found nothing.
        assertEquals(key, row[8])
        assertEquals("false", row[11])
    }

    @Test fun anUnansweredRunLeavesTheAnswerEmptyRatherThanZero() {
        val cells = history().exportCsv(listOf(run(null))).trimEnd().lines()[2].split(",")
        assertEquals("", cells[8])
        assertEquals("true", cells[11])
    }

    @Test fun noRunsStillGivesTheHeader() {
        val lines = history().exportCsv(emptyList()).trimEnd().lines()
        assertEquals(2, lines.size)
    }
}
