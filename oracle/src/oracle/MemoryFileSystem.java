package oracle;

import java.io.FileNotFoundException;
import java.util.HashMap;
import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;

import leekscript.compiler.AIFile;
import leekscript.compiler.Folder;
import leekscript.compiler.LeekScript;
import leekscript.compiler.resolver.FileSystem;

/**
 * The AI files of one scenario, in memory: one root folder per owner (the farmer), holding that
 * owner's files by path ("main.leek", "lib/util.leek"). Paths are what the site shows: relative
 * to the farmer's root, `/`-separated.
 *
 * A file's id (hence its compiled class name) hashes its owner, path and code: identical files
 * reuse the class compiled by an earlier fight of the same process, different code never does.
 */
final class MemoryFileSystem extends FileSystem {

	private final Map<Integer, Map<String, String>> files;
	private final Map<Integer, Folder> roots = new ConcurrentHashMap<>();

	MemoryFileSystem(Map<Integer, Map<String, String>> files) {
		this.files = files;
	}

	@Override
	public Folder getRoot() {
		return getRoot(0);
	}

	@Override
	public Folder getRoot(int owner) {
		return roots.computeIfAbsent(owner, o -> {
			var root = new Folder(0, o, "", "", null, null, this, 1);
			root.setParent(root);
			root.setRoot(root);
			return root;
		});
	}

	@Override
	public Folder getRoot(int owner, int farmer) {
		return getRoot(owner);
	}

	@Override
	public AIFile getFileById(int id, int farmer) {
		return null;
	}

	@Override
	public Folder getFolderById(int id, int farmer) {
		return null;
	}

	private static String join(Folder folder, String name) {
		return folder.getName().isEmpty() ? name : folder.getName() + "/" + name;
	}

	private Map<String, String> filesOf(int owner) {
		return files.getOrDefault(owner, Map.of());
	}

	@Override
	public Folder findFolder(String name, Folder folder) {
		var path = join(folder, name);
		var prefix = path + "/";
		boolean exists = filesOf(folder.getOwner()).keySet().stream().anyMatch(p -> p.startsWith(prefix));
		if (!exists) return null;
		return new Folder(0, folder.getOwner(), path, name, folder, getRoot(folder.getOwner()), this, 1);
	}

	@Override
	public AIFile findFile(String name, Folder folder) throws FileNotFoundException {
		var path = join(folder, name);
		var code = filesOf(folder.getOwner()).get(path);
		if (code == null) throw new FileNotFoundException(path);
		int id = (folder.getOwner() + ":" + path + ":" + code).hashCode() & 0xfffffff;
		return new AIFile(path, code, 1, LeekScript.LATEST_VERSION, folder, folder.getOwner(), id, false);
	}

	@Override
	public long getAITimestamp(AIFile ai) {
		return 1;
	}

	@Override
	public void loadDependencies(AIFile ai) {}

	@Override
	public long getFolderTimestamp(Folder folder) {
		return 0;
	}

	@Override
	public Iterable<AIFile> listAllFiles(int owner) {
		var result = new java.util.ArrayList<AIFile>();
		for (var path : filesOf(owner).keySet()) {
			var file = resolveOrNull(getRoot(owner), path);
			if (file != null) result.add(file);
		}
		return result;
	}

	@Override
	public Map<String, Long> listAllTimestamps(int owner) {
		var result = new HashMap<String, Long>();
		for (var path : filesOf(owner).keySet()) result.put(path, 1L);
		return result;
	}
}
