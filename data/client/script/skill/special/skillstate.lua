--Ken Nguyen
--if not STRING_HEAD then
--	Include("\\script\\lib\\string.lua")
--end
Include("\\script\\skill\\param2string.lua")

function skillLevelData(magicName,skillLevel)
	local paras = {}
	if(magicName == "attackspeed_v") then
		paras = {skillLevel*2,180*18,0}
		return Param2String(paras[1],paras[2],paras[3])
	end
	if(magicName == "castspeed_v") then
		paras = {skillLevel*2,180*18,0}
		return Param2String(paras[1],paras[2],paras[3])
	end
	if(magicName == "fastwalkrun_p") then
		paras = {skillLevel*2,180*18,0}
		return Param2String(paras[1],paras[2],paras[3])
	end
	if(magicName == "physicsres_p") then
		paras = {skillLevel*2,180*18,0}
		return Param2String(paras[1],paras[2],paras[3])
	end
	if(magicName == "poisonres_p") then
		paras = {skillLevel*2,180*18,0}
		return Param2String(paras[1],paras[2],paras[3])
	end
	if(magicName == "coldres_p") then
		paras = {skillLevel*2,180*18,0}
		return Param2String(paras[1],paras[2],paras[3])
	end
	if(magicName == "fireres_p") then
		paras = {skillLevel*2,180*18,0}
		return Param2String(paras[1],paras[2],paras[3])
	end
	if(magicName == "lightingres_p") then
		paras = {skillLevel*2,180*18,0}
		return Param2String(paras[1],paras[2],paras[3])
	end
	if(magicName == "fasthitrecover_v") then
		paras = {skillLevel*2,180*18,0}
		return Param2String(paras[1],paras[2],paras[3])
	end
	if(magicName == "stuntimereduce_p") then
		paras = {skillLevel*2,180*18,0}
		return Param2String(paras[1],paras[2],paras[3])
	end
	if(magicName == "poisontimereduce_p") then
		paras = {skillLevel*2,180*18,0}
		return Param2String(paras[1],paras[2],paras[3])
	end
	if(magicName == "freezetimereduce_p") then
		paras = {skillLevel*2,180*18,0}
		return Param2String(paras[1],paras[2],paras[3])
	end
	if(magicName == "fatallystrikeres_p") then
		paras = {skillLevel*2,180*18,0}
		return Param2String(paras[1],paras[2],paras[3])
	end
	if(magicName == "addphysicsdamage_p") then
		paras = {skillLevel*20,180*18,6}
		return Param2String(paras[1],paras[2],paras[3])
	end
	if(magicName == "addphysicsmagic_v") then
		paras = {skillLevel*10,180*18,0}
		return Param2String(paras[1],paras[2],paras[3])
	end
	if(magicName == "addpoisondamage_v") then
		paras = {10,10*skillLevel,10}
		return Param2String(paras[1],paras[2],paras[3])
	end
	if(magicName == "addpoisonmagic_v") then
		paras = {10,10*skillLevel,10}
		return Param2String(paras[1],paras[2],paras[3])
	end
	if(magicName == "addcolddamage_v") then
		paras = {skillLevel*10,180*18,0}
		return Param2String(paras[1],paras[2],paras[3])
	end
	if(magicName == "addcoldmagic_v") then
		paras = {skillLevel*10,180*18,0}
		return Param2String(paras[1],paras[2],paras[3])
	end
	if(magicName == "addfiredamage_v") then
		paras = {skillLevel*10,180*18,0}
		return Param2String(paras[1],paras[2],paras[3])
	end
	if(magicName == "addfiremagic_v") then
		paras = {skillLevel*10,180*18,0}
		return Param2String(paras[1],paras[2],paras[3])
	end
	if(magicName == "addlightingdamage_v") then
		paras = {skillLevel*10,180*18,0}
		return Param2String(paras[1],paras[2],paras[3])
	end
	if(magicName == "addlightingmagic_v") then
		paras = {skillLevel*10,180*18,0}
		return Param2String(paras[1],paras[2],paras[3])
	end
	if(magicName == "lifemax_v") then
		paras = {skillLevel*100,180*18,0}
		return Param2String(paras[1],paras[2],paras[3])
	end
	if(magicName == "manamax_v") then
		paras = {skillLevel*100,180*18,0}
		return Param2String(paras[1],paras[2],paras[3])
	end
	if(magicName == "lucky_v") then
		paras = {skillLevel*2,180*18,0}
		return Param2String(paras[1],paras[2],paras[3])
	end
	if(magicName == "expenhance_p") then
		paras = {skillLevel*10,180*18,0}
		return Param2String(paras[1],paras[2],paras[3])
	end
	if(magicName == "lifereplenish_v") then
		paras = {skillLevel*2,180*18,0}
		return Param2String(paras[1],paras[2],paras[3])
	end
	if(magicName == "manareplenish_v") then
		paras = {skillLevel*2,180*18,0}
		return Param2String(paras[1],paras[2],paras[3])
	end
	if(magicName == "lifemax_p") then
		paras = {skillLevel*5,180*18,0}
		return Param2String(paras[1],paras[2],paras[3])
	end
	if(magicName == "manamax_p") then
		paras = {skillLevel*5,180*18,0}
		return Param2String(paras[1],paras[2],paras[3])
	end
	if(magicName == "allres_p") then
		paras = {skillLevel*2,180*18,0}
		return Param2String(paras[1],paras[2],paras[3])
	end
	
end

function GetSkillLevelData(levelname, data, level)
	return skillLevelData(levelname,level)
end
