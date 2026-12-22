package app.quire.notes.core

import org.junit.Assert.assertEquals
import org.junit.Test

class LinksTest {
    /** [text] after [old] became [new] in a folder that holds [old] and [others]. */
    private fun follow(text: String, old: String, new: String, vararg others: String) =
        Links.follow(text, old, new, Md.buildNames(others.toList() + old), Md.buildNames(others.toList() + new))

    @Test
    fun aRenameChangesTheNameAndThePath() {
        assertEquals("[[Tur]] [[Work/Tur]]", follow("[[Plan]] [[Work/Plan]]", "Work/Plan.md", "Work/Tur.md"))
        assertEquals("[[Tur|alias]] [[Work/Tur|a|b]]", follow("[[ plan |alias]] [[work/PLAN|a|b]]", "Work/Plan.md", "Work/Tur.md"))
        assertEquals("[[Blåbær 🫐]]", follow("[[Økt på kjøkkenet]]", "Økt på kjøkkenet.md", "Blåbær 🫐.md"))
        assertEquals("[[\$1 (a+b).*]]", follow("[[A (b) +c]]", "A (b) +c.md", "\$1 (a+b).*.md"))
    }

    @Test
    fun otherLinksStay() {
        assertEquals("[[Plans]] [[Plan]", follow("[[Plans]] [[Plan]", "Plan.md", "Tur.md", "Plans.md"))
        assertEquals("[[Work/Plan]] [[nothing]]", follow("[[Work/Plan]] [[nothing]]", "Plan.md", "Tur.md", "Work/Plan.md"))
        // By name, the note in the root comes first, and then the first folder.
        assertEquals("[[Plan]]", follow("[[Plan]]", "Work/Plan.md", "Work/Tur.md", "Plan.md"))
        assertEquals("[[Plan]]", follow("[[Plan]]", "Work/Plan.md", "Work/Tur.md", "Archive/Plan.md"))
        assertEquals("[[Tur]]", follow("[[Plan]]", "Archive/Plan.md", "Archive/Tur.md", "Work/Plan.md"))
    }

    @Test
    fun aNameThatOpensAnotherNoteBecomesAPath() {
        assertEquals("[[Work/Tur]]", follow("[[Plan]]", "Work/Plan.md", "Work/Tur.md", "Archive/Tur.md"))
        assertEquals("[[Zoo/Plan|x]]", follow("[[Plan|x]]", "Plan.md", "Zoo/Plan.md", "Drafts/Plan.md"))
    }

    @Test
    fun aMoveChangesOnlyLinksWithTheFolderInThem() {
        assertEquals("[[plan]] [[Done/Plan]]", follow("[[plan]] [[work/plan]]", "Work/Plan.md", "Done/Plan.md"))
        assertEquals("[[Plan]] [[Plan|x]]", follow("[[Plan]] [[Work/Plan|x]]", "Work/Plan.md", "Plan.md"))
        assertEquals("[[Plan]]", follow("[[Plan]]", "Plan.md", "Work/Plan.md"))
    }

    @Test
    fun aNewCaseOfTheSameNameShowsInTheLinks() {
        assertEquals("[[ideas]]", follow("[[Ideas]]", "Ideas.md", "ideas.md"))
    }

    @Test
    fun aLinkWithACharacterThatNoFileNameHasFollowsToo() {
        assertEquals("[[Tur]] [[Work/Tur|x]]", follow("[[What: now]] [[Work/What: now|x]]", "Work/What- now.md", "Work/Tur.md"))
        assertEquals("[[Når_]]", follow("[[Hva nå?]]", "Hva nå_.md", "Når_.md"))
        assertEquals("[[What: now]]", follow("[[What: now]]", "What- now.md", "Work/What- now.md"))
    }

    /** In a table, the alias has a backslash before its bar. Without it, the row gets one more cell. */
    @Test
    fun aLinkInATableKeepsItsBackslash() {
        assertEquals("| [[Tur\\|x]] | [[Tur]] |", follow("| [[Plan\\|x]] | [[/Plan]] |", "Plan.md", "Tur.md"))
    }

    /** A click on a link, the way it is drawn and this list follow one rule. */
    @Test
    fun aNoteListsEachLinkThatOpensIt() {
        val files = mapOf(
            "Plan.md" to "",
            "What- now.md" to "",
            "Turer/Hva nå_.md" to "",
            "Links.md" to "[[Plan.md]] [[What: now|x]] [[Turer/Hva nå?]] [[Hva nå?]] [[./plan]] [[/Plan\\|p]] [[/Hva nå?]]",
        )
        for ((note, n) in listOf("Plan.md" to 3, "What- now.md" to 1, "Turer/Hva nå_.md" to 2)) {
            assertEquals(note, listOf(Backlink("Links.md", n)), Md.backlinks(files, note))
        }
    }
}
