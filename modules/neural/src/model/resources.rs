//! Named resources of a 64-bit Windows DLL.

use anyhow::{Context, anyhow};
use object::{
    LittleEndian as LE,
    pe::RT_RCDATA,
    read::pe::{PeFile64, ResourceDirectory, ResourceDirectoryTable, SectionTable},
};

pub struct Resources<'data> {
    file: &'data [u8],
    sections: SectionTable<'data>,
    directory: ResourceDirectory<'data>,
}

impl<'data> Resources<'data> {
    pub fn parse(file: &'data [u8]) -> anyhow::Result<Self> {
        let pe = PeFile64::parse(file).context("it is not a 64-bit Windows DLL")?;
        let sections = pe.section_table();
        let directory = pe
            .data_directories()
            .resource_directory(file, &sections)
            .context("its resource section is damaged")?
            .context("it has no resources, so it is not nvngx_dlssnr.dll")?;

        Ok(Self { file, sections, directory })
    }

    /// The first language of the raw data resource called `name`, or `None` when the DLL has no such resource.
    pub fn raw_data(&self, name: &str) -> anyhow::Result<Option<&'data [u8]>> {
        let Some(names) = self.raw_data_names()? else { return Ok(None) };

        for entry in names.entries {
            let Some(entry_name) = entry.name_or_id().name() else { continue };
            if entry_name.to_string_lossy(self.directory)? != name {
                continue;
            }
            let languages = entry.data(self.directory)?.table();
            return languages.and_then(|table| self.first_data(&table).transpose()).transpose();
        }

        Ok(None)
    }

    fn raw_data_names(&self) -> anyhow::Result<Option<ResourceDirectoryTable<'data>>> {
        let types = self.directory.root()?;
        let raw = types.entries.iter().find(|entry| entry.name_or_id().id() == Some(RT_RCDATA));

        match raw {
            Some(entry) => Ok(entry.data(self.directory)?.table()),
            None => Ok(None),
        }
    }

    fn first_data(&self, languages: &ResourceDirectoryTable<'data>) -> anyhow::Result<Option<&'data [u8]>> {
        let Some(entry) = languages.entries.first() else { return Ok(None) };
        let Some(location) = entry.data(self.directory)?.data() else { return Ok(None) };

        let (address, size) = (location.offset_to_data.get(LE), location.size.get(LE));
        self.sections
            .pe_data_at(self.file, address)
            .and_then(|data| data.get(..usize::try_from(size).ok()?))
            .map(Some)
            .ok_or_else(|| anyhow!("a resource lies outside the file, which is probably truncated"))
    }
}
