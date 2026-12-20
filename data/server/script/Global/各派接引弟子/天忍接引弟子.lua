-- 天忍接引弟子 模板 天忍死士
-- By: Dan_Deng(2003-10-28) 由人物对话修改而来
-- Update: Dan_Deng(2004-05-25) 体服技能全开修改（调用外部文件方式）
Include("\\script\\task\\newtask\\newtask_head.lua")
Include("\\script\\task\\newtask\\education\\knowmagic.lua")
Include("\\script\\global\\skills_table.lua")
Include("\\script\\global\\map_helper.lua")
Include( "\\script\\missions\\freshman_match\\head.lua" )
npc_name = "Thiên Nhẫn Tử Sĩ "

function default_talk()
	player_Faction = GetFaction()
	Uworld1000 = nt_getTask(1000)
	if (( Uworld1000 == 240 ) or ( Uworld1000 == 250 )) and ( GetLastFactionNumber() == 7 ) then
			nt_setTask(1000,250)
			Talk(1,"Uworld1000_jiaoyutianren","Ngươi đã là đệ tử của bổn phái, không cần đi nữa, có thể trực tiếp gặp Long Ngũ nói chuyện.")
	elseif (player_Faction == "emei") then
		Talk(1,"","Nếu Nga My phái chịu gia nhập bổn giáo, vậy thì bọn ta suốt ngày đều được ngắm nhìn người đẹp! Ôi! Sung sướng chết đi thôi!")
	elseif (player_Faction == "cuiyan") then
		Talk(1,"","Sớm đã nghe con gái phương Nam sắc đẹp nghiêng thành, hôm nay được gặp đây, quả là tiếng đồn không ngoa")
	elseif (player_Faction == "tangmen") then
		Talk(1,"","Giáo chủ của bổn giáo luôn có lòng mong mỏi quý giáo cùng gia nhập, vinh hoa phú quý, cao quan bổng lộc, hưởng cả đời không hết!")
	elseif (player_Faction == "wudu") then
		Talk(1,"","Thiên Nhẫn và Ngũ Đôc giáo mà hợp thành Nam công Bắc kích, Trung Nguyên sớm muộn cũng rơi vào tay chúng ta")
	elseif (player_Faction == "tianwang") then
		Talk(1,"","Không ai có thể ngăn cản được sự nghiệp hùng bá Trung nguyên của Thiên Nhẫn giáo")
	elseif (player_Faction == "shaolin") then
		Talk(1,"","Cao thủ Thiếu Lâm phái của các ngươi đã sắp quy tiên hết rồi!Nhân tài trẻ tuổi lại chẳng có mấy người! Xem ra Thiếu Lâm cũng đã sắp đến ngày tận nghiệp! Ha! Ha! Ha!")
	elseif (player_Faction == "wudang") then
		Talk(1,"","Ta đã nghe Nội công, kiếm thuật của Võ Đang lừng danh Trung nguyên! Có cơ hội nhất định phải thỉnh giáo!")
	elseif (player_Faction == "kunlun") then
		Talk(1,"","Côn Lôn phái các ngươi hùng cứ Tây Vực,có dã tâm dòm ngó Trung nguyên đã lâu. Sẽ có  một ngày bổn giáo và các ngươi phân chia cao thấp tại Trung Nguyên")
	elseif (player_Faction == "tianren") then
		Say("Nhiệm vụ đã hoàn thành chưa?",4,"Nhiệm vụ đã hoàn thành! Hãy đưa ta về Tổng đàn!/return_yes","Tìm hiểu khu vực luyện công/map_help","Tìm hiểu võ nghệ bổn môn/skill_help","Không hỏi nữa!/no")
--		Say("天忍死士：不好意思，因为有些人的任务状态不正确，我们正在重新为门下弟子进行检查。你要检查你的任务状态吗？如果你认为你的状态是正确的就不必检查了。",2,"检查/tr_check_yes","不用了/tr_check_no")
	elseif (player_Faction == "gaibang") then
		Talk(1,"","Tên ăn mày này muốn trà trộn vào đây làm gian tế ư?")
	elseif (nt_getTask(75) == 255) then		-- 学了野球拳的，不允许再入门派
		Talk(1,"","Tự học khổ luyện! Tiền đồ rất sáng lạn! Tại hạ vô cùng bội phục!")
	else
		UTask_tr = nt_getTask(4)
		if ((UTask_tr > 5*256) and (UTask_tr < 10*256)) then		-- 入门任务中
			Talk(1,"","Ngươi đã tiếp nhận nhiệm vụ nhập môn nhưng đến giờ vẫn chưa hoàn thành. Hãy mau lên Hoa Sơn mang Vũ Vương kiếm về đây!")
		elseif (UTask_tr >= 70*256) and (player_Faction ~= "tianren") then					--已经出师
			Say("Nghe nói ngươi sau khi xuất sư đã lập nên nhiều công danh! Quả không hổ danh là đệ tử của bổn phái",3,"Tìm hiểu sở trường luyện công/map_help","Tìm hiểu võ nghệ bổn môn/skill_help","Kết thúc đối thoại/no")
		else
			Talk(1,"select","Giáo chủ của bổn giáo là Hoàn Nhan Hùng Liệt. Danh chấn thiên hạ! Hoàng đế Kim quốc cũng phải nhường 3 phần. Cao thủ của bổn giáo nhiều vô số! Nhân tài ngọa hổ tàng long")
		end
	end
end;

function select()
	UTask_tr = nt_getTask(4)
	UTask_gb = nt_getTask(8)
	if ((UTask_gb > 5*256) and (UTask_gb < 10*256)) then		-- 已接了丐帮入门任务
		Talk(1,"","Nam triều u mê! Tội gì các ngươi cứ phải bán mình cho cái gã họ Triệu ngu ngốc đó vậy?")
	elseif (GetSeries() == 3) and (GetCamp() == 0) and (UTask_gb < 5*256) and (UTask_tr < 5*256) then		--火系、未入丐帮天忍
		if (GetLevel() >= 10) then						--等级达到十级
			Say("Có muốn gia nhập bổn giáo không?", 3, "Gia nhập Thiên Nhẫn giáo/yes", "Không gia nhập/no","Tìm hiểu tinh hoa võ nghệ các môn phái/Uworld1000_knowmagic")
		else
			Talk(1,"","Căn bản của ngươi còn kém lắm! Hãy đi luyện tập thêm, bao giờ đến <color=Red>cấp 10<color> lại đến tìm ta!")
		end
	end
end;

function yes()
	Uworld1000 = nt_getTask(1000)
	if ( Uworld1000 == 240 ) or ( Uworld1000 == 250 ) then
		nt_setTask(1000,260)
	end
	Talk(1,"","Gia nhập bổn giáo cần phải chấp hành hiệu lệnh! Mạnh được yếu thua chính là tôn chỉ của bổn giáo! Ngươi hãy tự dùng thực lực để chứng minh mình!")
	SetRevPos(49,28)	 						--设置重生点
	nt_setTask(4, 10*256)
	SetFaction("tianren")      					--玩家加入天忍教
	SetCamp(2)
	SetCurCamp(2)
	SetRank(55)							--设置称号
	nt_setTask(137,64)
	SetLastFactionNumber(7)
	Msg2Player("Gia nhập Thiên Nhẫn giáo, trở thành Sát thủ. Học được võ công: Tàn Dương Như Huyết; Đơn Chỉ Liệt Diệm")
	AddNote("Gia nhập Thiên Nhẫn giáo, trở thành Sát thủ ")
	Msg2Faction("tianren",GetName().."từ hôm nay gia nhập Thiên Nhẫn giáo! Xin bái kiến các vị đạo huynh sư tỷ! Mong các vị quan tâm chỉ giáo!",GetName())
-- 直接处理流程
--	nt_setTask(4,80*256)
--	SetRank(81)
--	Msg2Player("欢迎你加入天忍教，测试中直接学会本门所有技能。")
	add_tr(GetLevel())			-- 调用skills_table.lua中的函数，参数为学到多少级技能。
-- 结束
---off--	NewWorld(49, 1644, 3215)					--把玩家传送到门派入口

end;

function return_yes()
	NewWorld(49, 1644, 3215)			--把玩家传送到门派入口
end;

function tr_check_yes()
	if (GetSeries() ~= 3) then
		Talk(1,"","Ngươi không thuộc nhóm Ngũ hành hệ Hỏa của ta, đến đây làm gì? Hãy lên diễn đàn học hỏi đi!")
	elseif (HaveMagic(148) >= 0) then		-- 做完了50级任务,七杀神拳
		nt_setTask(4,60*256)
		Talk(1,"","Ta đã phục hồi lại trạng thái nhiệm vụ của ngươi! Bây giờ ngươi có thể đi nhận nhiệm vụ xuất sư ")
	elseif (HaveMagic(146) >= 0) then		-- 做完了40级任务,五行阵
		nt_setTask(4,50*256)
		Talk(1,"","Ta đã chỉnh lý lại trạng thái nhiệm vụ của ngươi. Ngươi đã hoàn thành nhiệm vụ cấp 40.")
	elseif (HaveMagic(141) >= 0) then		-- 做完了30级任务,烈火情天
		nt_setTask(4,40*256)
		Talk(1,"","Ta đã chỉnh lý lại trạng thái nhiệm vụ của ngươi. Ngươi đã hoàn thành nhiệm vụ cấp 30.")
	elseif (HaveMagic(138) >= 0) then		-- 做完了20级任务,推山填海
		nt_setTask(4,30*256)
		Talk(1,"","Ta đã chỉnh lý lại trạng thái nhiệm vụ của ngươi. Ngươi đã hoàn thành nhiệm vụ cấp 20.")
	elseif (HaveMagic(131) >= 0) then		-- 做完了10级任务,天忍矛法
		nt_setTask(4,20*256)
		Talk(1,"","Ta đã chỉnh lý lại trạng thái nhiệm vụ của ngươi. Ngươi đã hoàn thành nhiệm vụ cấp 10.")
	else
		nt_setTask(4,10*256)
		Talk(1,"","Ta đã chỉnh lý lại trạng thái nhiệm vụ của ngươi. Ngươi đã có thể nhận nhiệm vụ cấp 10.")
	end
end

function tr_check_no()
	Say("Nhiệm vụ đã hoàn thành chưa?",2,"Nhiệm vụ đã hoàn thành! Hãy đưa ta về Tổng đàn!/return_yes","Không hỏi nữa!/return_no")
end

function Uworld1000_jiaoyutianren()
	nt_setTask(1000,260)
	Msg2Player("Đệ tử tiếp dẫn Thiên Nhẫn bảo bạn đã là đệ tử của môn phái, có thể trực tiếp đi gặp Long Ngũ nói chuyện.")
end

function no()
end;
